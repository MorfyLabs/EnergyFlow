"""Estado do nobreak: leitura atual, histórico, eventos e textos (Nucleo.java + Status.java)."""

from __future__ import annotations

import time

from . import demo, detector, eventos
from .banco import Banco
from .detector import CARREGANDO, DESCARREGANDO, INDEFINIDO, Detector

PADRAO = {"ip": "", "mah": 2500, "watts": 8, "limite": 20, "av_energia": True, "av_cheia": True,
          "av_baixa": True, "av_sinal": True, "tema": 1, "modelo": 0, "bandeja": True,
          "alertas": True, "aviso_proprio": True, "pet": False, "pet_por_cima": True, "pet_raio": 60,
          "pet_parado": False, "quedaDesde": 0, "vistoEm": 0, "espAte": 0}


class Estado:
    def __init__(self, banco: Banco, prefs: dict, avisar=lambda tipo: None, agora=time.time,
                 relogio=time.monotonic) -> None:
        self.banco, self.prefs = banco, prefs
        self.avisar, self._agora, self._relogio = avisar, agora, relogio
        self.detector = Detector()
        self.conectado = False
        self.volts = 0.0
        self.porcento = 0
        self.uptime = 0
        self.modo, self.cheia = INDEFINIDO, False
        self.versao = 0  # muda quando entra evento ou histórico novo
        self.demo = False
        self._falhas = 0
        self._resposta = self._tentou = relogio()
        self._minuto = -1
        self._buraco = 0  # última leitura antes de um tempo sem o computador acompanhar
        self._soma: list[int] = []
        self._gravado = -100.0
        self._ultimo_modo = INDEFINIDO
        self._era_cheia: bool | None = None
        self._em_queda = prefs.get("quedaDesde", 0) > 0 and self.agora() - prefs.get("vistoEm", 0) < 180
        self._avisou_baixa = self._sem_sinal = False
        self._baixa_desde = self._ultima_boa = 0.0

    def agora(self) -> int:
        return int(self._agora())

    def precisa_procurar(self) -> bool:
        return not self.prefs.get("ip") or self._falhas >= 2

    def na_bateria(self) -> bool:
        return self.modo == DESCARREGANDO if self.demo else self._em_queda

    def aplicar(self, dados: dict | None) -> None:
        """Uma resposta do ESP32 (ou None se ele não respondeu)."""
        if self.demo:
            return
        agora = self._relogio()
        if agora - self._tentou > 60:  # o PC dormiu (ou o app parou): os 90 s começam de novo
            self._resposta = agora
        self._tentou = agora
        self.conectado = dados is not None
        if dados is None:
            self._falhas += 1
            if not self._sem_sinal and self.prefs.get("ip") and agora - self._resposta > 90:
                self._sem_sinal = True
                self._registrar(eventos.SEM_SINAL)
            return
        self._falhas = 0
        self._resposta = agora
        self.volts = float(dados["tensao"])
        self.uptime = int(dados.get("uptime", 0))
        self.detector.adicionar(int(agora * 1000), self.volts)
        self.modo, self.cheia = self.detector.modo, self.detector.cheia
        self.porcento = detector.porcentagem(self.volts)
        self._acumular(int(self.volts * 1000 + 0.5))
        self._detectar(agora)

    def aplicar_demo(self, segundos: float) -> None:
        self.porcento, self.volts, self.modo, self.cheia = demo.leitura(segundos)
        self.conectado = True
        self.uptime = 3 * 86400 + 5 * 3600 + 17 * 60 + int(segundos)

    def _acumular(self, mv: int) -> None:
        t = self.agora() // 60 * 60
        if t != self._minuto:
            self.salvar_minuto()
            self._minuto, self._soma = t, []
        self._soma.append(mv)
        if self._relogio() - self._gravado >= 10:
            self.salvar_minuto()

    def salvar_minuto(self) -> None:
        if not self._soma or self.demo:
            return
        v = self._soma
        self.banco.gravar(self._minuto, sum(v) // len(v), min(v), max(v))
        self._gravado = self._relogio()
        visto, agora = self.prefs.get("vistoEm", 0), self.agora()
        if visto and agora - visto > 600 and not self._buraco:
            self._buraco = visto
        self.prefs["vistoEm"] = agora

    def _detectar(self, agora: float) -> None:
        parado = agora - self._ultima_boa if self._ultima_boa else 0
        if parado > 180:  # o que aconteceu no meio é desconhecido
            self._encerrar_queda()
            self._ultimo_modo, self._era_cheia, self._baixa_desde = INDEFINIDO, None, 0
        self._ultima_boa = agora
        if self._sem_sinal:
            self._sem_sinal = False
            self._registrar(eventos.SINAL)
        mudanca = eventos.transicao(self._em_queda, self._ultimo_modo, self.modo, self.cheia,
                                    parado > 60)
        if mudanca == eventos.QUEDA:
            self._em_queda = True
            self.prefs["quedaDesde"] = self.agora()
            self._registrar(eventos.QUEDA)
        elif mudanca == eventos.VOLTOU:
            self._encerrar_queda()
            self._registrar(eventos.VOLTOU)
        self._ultimo_modo = self.modo
        if self.cheia and self._era_cheia is False and self.modo == CARREGANDO:
            self._registrar(eventos.CHEIA)
        self._era_cheia = self.cheia

        limite = self.prefs.get("limite", 20)
        if self.porcento > limite:
            self._baixa_desde = 0
        elif not self._baixa_desde:
            self._baixa_desde = agora
        # Só conta se continuar baixa por 20 s: uma leitura isolada não vale
        if self._baixa_desde and agora - self._baixa_desde >= 20 and not self._avisou_baixa:
            self._avisou_baixa = True
            self._registrar(eventos.BAIXA)
        elif self.porcento > limite + 5:
            self._avisou_baixa = False

    def _encerrar_queda(self) -> None:
        self._em_queda = False
        self.prefs["quedaDesde"] = 0

    def _registrar(self, tipo: int) -> None:
        self.banco.evento(self.agora(), tipo, int(self.volts * 1000 + 0.5))
        self.versao += 1
        self.avisar(tipo)

    def importar(self, linhas: list[tuple[int, int, int, int]]) -> int:
        """Histórico do ESP32; devolve quantas linhas eram novas."""
        if not linhas:
            return 0
        novas = self.banco.importar(linhas)
        if self._buraco:
            desde, self._buraco = self._buraco, 0
            antigos = self.banco.eventos_desde(desde - 3600)
            for e in eventos.reconstruir(linhas, desde + 300, antigos):
                self.banco.evento(e.t, e.tipo, e.mv)
                novas += 1
        self.prefs["espAte"] = max(self.prefs.get("espAte", 0), max(linha[0] for linha in linhas))
        if novas:
            self.versao += 1
        return novas

    # ------------------------------------------------------------ textos

    def nome(self) -> str:
        limite = self.prefs.get("limite", 20)
        if not self.conectado:
            return "Sem leitura"
        if self.cheia:
            return "Carregada"
        if self.modo == CARREGANDO:
            return "Carregando"
        if self.porcento <= 5:
            return "Bateria crítica"
        if self.porcento <= limite:
            return "Bateria baixa"
        return "Na bateria" if self.modo == DESCARREGANDO else "Estável"

    def explicacao(self) -> str:
        if not self.conectado:
            return "Aguardando o ESP32"
        if self.cheia:
            return "Carga completa (estimativa)"
        if self.modo == CARREGANDO:
            return "A tensão subiu e se manteve: provavelmente na tomada"
        if self.modo == DESCARREGANDO:
            return "A tensão caiu e se manteve: possível falta de energia"
        return "Sem carga nem consumo perceptível"

    def fluxo(self) -> int:
        if not self.conectado or self.cheia:
            return 0
        return 1 if self.modo == CARREGANDO else -1 if self.modo == DESCARREGANDO else 0

    def energia(self) -> str:
        if not self.conectado:
            return "--"
        return {CARREGANDO: "Tomada", DESCARREGANDO: "Bateria"}.get(self.modo, "Estável")

    def nivel(self) -> str:
        if not self.conectado:
            return "--"
        p = self.porcento
        return "Cheia" if p > 75 else "Boa" if p > 45 else \
            "Média" if p > self.prefs.get("limite", 20) else "Baixa"

    def autonomia_minutos(self) -> int:
        ah = self.prefs.get("mah", 2500) / 1000
        horas = ah * 11.1 * (self.porcento / 100) * 0.85 / max(1, self.prefs.get("watts", 8))
        return int(horas * 60 + 0.5)


def duracao(segundos: int) -> str:
    minutos = segundos // 60
    if minutos < 1:
        return f"{segundos} s"
    return f"{minutos} min" if minutos < 60 else f"{minutos // 60} h {minutos % 60} min"

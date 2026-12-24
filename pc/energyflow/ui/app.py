"""Liga tudo: rede, histórico, janela, bandeja, alertas e o mascote solto."""

from __future__ import annotations

import json
import os
import sys
import threading
import time
import traceback
from http.client import HTTPException
from pathlib import Path

from PySide6.QtCore import QObject, QProcess, Qt, QTimer, QUrl, Signal
from PySide6.QtGui import QAction, QColor, QDesktopServices, QIcon, QPainter, QPixmap
from PySide6.QtNetwork import QAbstractSocket, QLocalServer, QLocalSocket, QNetworkInterface
from PySide6.QtWidgets import QApplication, QFileDialog, QMenu, QMessageBox, QSystemTrayIcon

from .. import __version__, windows
from ..nucleo import atualiza, demo, eventos, rede
from ..nucleo.banco import Banco
from ..nucleo.estado import PADRAO, Estado
from . import logo, relatorio, tema
from .aviso import Avisos, tela_cheia_exclusiva
from .janela import Janela, humor_de
from .pet import Pet

_INSTANCIA = "EnergyFlow-MorfyLabs"


def pasta_dos_dados() -> Path:
    base = os.environ.get("APPDATA") or str(Path.home() / ".config")
    pasta = Path(base) / "EnergyFlow"
    pasta.mkdir(parents=True, exist_ok=True)
    return pasta


def placas() -> list[tuple[str, str | None]]:
    """(IP, broadcast) de cada placa de rede ativa."""
    lista = []
    for placa in QNetworkInterface.allInterfaces():
        marcas = placa.flags()
        if not marcas & QNetworkInterface.InterfaceFlag.IsUp or marcas & QNetworkInterface.InterfaceFlag.IsLoopBack:
            continue
        for entrada in placa.addressEntries():
            ip = entrada.ip()
            if ip.protocol() != QAbstractSocket.NetworkLayerProtocol.IPv4Protocol:
                continue
            texto = ip.toString()
            if texto.startswith("169.254."):
                continue
            lista.append((texto, entrada.broadcast().toString() or None))
    return lista


def ler_prefs(caminho: Path) -> dict:
    prefs = dict(PADRAO)
    try:
        dados = json.loads(caminho.read_text(encoding="utf-8"))
        prefs.update({k: v for k, v in dados.items()
                      if k not in PADRAO or type(v) is type(PADRAO[k])})
    except (OSError, ValueError, AttributeError):
        pass
    return prefs


def icone_bandeja(porcento: int, cor: QColor) -> QIcon:
    """A porcentagem em um quadradinho da cor do estado."""
    pix = QPixmap(64, 64)
    pix.fill(Qt.GlobalColor.transparent)
    p = QPainter(pix)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(cor)
    p.drawRoundedRect(0, 0, 64, 64, 18, 18)
    p.setPen(QColor("#0B0F22"))
    p.setFont(tema.fonte(30 if porcento >= 100 else 38, 700))
    p.drawText(pix.rect(), Qt.AlignmentFlag.AlignCenter, str(porcento))
    p.end()
    return QIcon(pix)


class Rede(QObject):
    """Conversa com o ESP32 fora da thread da tela."""

    leitura = Signal(object, str)  # resposta (ou None), IP usado
    achou = Signal(str)
    nao_achou = Signal()
    historico = Signal(object)

    def __init__(self, prefs: dict) -> None:
        super().__init__()
        self.prefs = prefs
        self.precisa_procurar = lambda: not prefs.get("ip")
        self.visivel = True
        self.pausada = False
        self.acordar = threading.Event()
        self._parar = False
        self._procurar_ja = False
        self.placas: list = []
        self._fio = threading.Thread(target=self._rodar, daemon=True)

    def comecar(self) -> None:
        self._fio.start()

    def parar(self) -> None:
        self._parar = True
        self.acordar.set()

    def procurar(self) -> None:
        self._procurar_ja = True
        self.acordar.set()

    def _rodar(self) -> None:
        self._procurou = self._historico_em = -1e9
        while not self._parar:
            try:
                self._uma_volta()
            except Exception:  # um erro inesperado não pode parar o monitoramento
                sys.excepthook(*sys.exc_info())
            self.acordar.wait(2)
            self.acordar.clear()

    def _uma_volta(self) -> None:
            agora = time.monotonic()
            if not self.pausada:
                espera = 10 if self.visivel else 60
                if self._procurar_ja or (self.precisa_procurar() and agora - self._procurou >= espera):
                    pedido, self._procurar_ja, self._procurou = self._procurar_ja, False, agora
                    ip = rede.procurar(self.placas)
                    if ip:
                        self.achou.emit(ip)
                        self.prefs["ip"] = ip
                    elif pedido:
                        self.nao_achou.emit()
                ip = self.prefs.get("ip", "")
                if ip:
                    resposta = rede.ler(ip)
                    self.leitura.emit(resposta, ip)
                    if resposta and time.monotonic() - self._historico_em >= 300:
                        self._historico_em = time.monotonic()
                        self._historico(ip)

    def _historico(self, ip: str) -> None:
        agora = int(time.time())
        try:
            linhas = rede.historico(ip, self.prefs.get("espAte", 0), agora)
        except (OSError, HTTPException, ValueError):
            return  # firmware antigo, sem histórico
        if linhas:
            self.historico.emit(linhas)


class Atualizador(QObject):
    """Procura e baixa fora da thread da tela."""

    mudou = Signal(str, str)  # texto, texto do botão ("" = ocupado)
    pronto = Signal(str)  # instalador baixado e conferido

    def __init__(self, pasta: Path) -> None:
        super().__init__()
        self.pasta = pasta
        self.nova: atualiza.Versao | None = None
        self.texto, self.botao = "", "Procurar atualização"
        self.mudou.connect(self._guardar)

    def _guardar(self, texto: str, botao: str) -> None:
        self.texto, self.botao = texto, botao

    def agir(self) -> None:
        if not self.botao:
            return
        alvo = self._baixar if self.nova else self._procurar
        self.mudou.emit("Baixando…" if self.nova else "Procurando…", "")
        threading.Thread(target=alvo, daemon=True).start()

    def _procurar(self) -> None:
        try:
            self.nova = atualiza.procurar(__version__)
        except (OSError, ValueError, KeyError):
            self.mudou.emit("Não deu para procurar agora. Confira a internet.", "Procurar atualização")
            return
        if self.nova:
            self.mudou.emit(f"Versão {self.nova.versao} disponível. {self.nova.notas}", "Baixar e instalar")
        else:
            self.mudou.emit("Você está na versão mais recente.", "Procurar atualização")

    def _baixar(self) -> None:
        try:
            caminho = atualiza.baixar(self.nova, self.pasta,
                                      lambda pct: self.mudou.emit(f"Baixando… {pct}%", ""))
        except (OSError, ValueError) as erro:
            self.mudou.emit(f"Não deu para baixar: {erro}", "Baixar e instalar")
            return
        self.mudou.emit("Instalando…", "")
        self.pronto.emit(str(caminho))


class Programa(QObject):
    def __init__(self, app: QApplication, pasta: Path, com_rede: bool = True) -> None:
        super().__init__()
        self.app, self.pasta = app, pasta
        self.arquivo = pasta / "config.json"
        self.prefs = ler_prefs(self.arquivo)
        self._salvo = json.dumps(self.prefs, sort_keys=True)
        self.banco = Banco(str(pasta / "historico.db"))
        self.banco.limpar_antigos()
        self.estado = Estado(self.banco, self.prefs, self.avisar)
        self.real = self.estado
        self._inicio_demo = 0.0
        self.aplicar_tema()
        self.avisos = Avisos(self.mostrar)

        self.janela = Janela()
        self.janela.setWindowIcon(logo.icone())
        self.janela.mudou.connect(self.mudou)
        self.pet = Pet(self.prefs)
        self.pet.abrir.connect(self.mostrar)
        self.pet.mudou.connect(self.opcoes_do_pet)

        self.bandeja = QSystemTrayIcon(logo.icone())
        menu = QMenu()
        menu.addAction("Abrir o EnergyFlow").triggered.connect(self.mostrar)
        self.acao_pet = QAction("Mascote na área de trabalho", menu)
        self.acao_pet.setCheckable(True)
        self.acao_pet.setChecked(self.prefs["pet"])
        self.acao_pet.triggered.connect(self._pet_pela_bandeja)
        menu.addAction(self.acao_pet)
        menu.addSeparator()
        menu.addAction("Sair").triggered.connect(self.sair)
        self._menu = menu
        self.bandeja.setContextMenu(menu)
        self.bandeja.activated.connect(self._clicou_na_bandeja)
        self.bandeja.messageClicked.connect(self.mostrar)
        self.bandeja.show()
        self._icone_atual = None

        self.atualizador = Atualizador(pasta)
        self.atualizador.mudou.connect(lambda *_: self._mostrar_atualizacao())
        self.atualizador.pronto.connect(self._instalar)
        self.janela.montar(self.estado, False)
        self.rede = Rede(self.prefs)
        self.rede.precisa_procurar = self.real.precisa_procurar
        self.rede.leitura.connect(self.chegou)
        self.rede.historico.connect(self.chegou_historico)
        self.rede.achou.connect(lambda ip: self.janela.ajustes.busca.setText(f"Encontrado: {ip}"))
        self.rede.nao_achou.connect(lambda: self.janela.ajustes.busca.setText(
            "Não encontrado. Confira se o computador está no mesmo Wi-Fi."))
        self.rede.placas = placas()
        self._placas_em = time.monotonic()
        if com_rede:
            self.rede.comecar()
        self.relogio = QTimer(self)
        self.relogio.timeout.connect(self.tique)
        self.relogio.start(1000)
        app.styleHints().colorSchemeChanged.connect(self._tema_do_windows)
        self.pet.aplicar()
        self.atualizar()

    # ------------------------------------------------------------ dados

    def chegou(self, resposta, ip: str) -> None:
        if self.estado is self.real and ip == self.prefs.get("ip"):
            self.real.aplicar(resposta)
            self.atualizar()

    def chegou_historico(self, linhas) -> None:
        if self.estado is self.real and self.real.importar(linhas):
            self.atualizar()

    def tique(self) -> None:
        agora = time.monotonic()
        if self.estado is not self.real:
            self.estado.aplicar_demo(agora - self._inicio_demo)
            self.atualizar()
        elif not self.real.conectado:
            self.atualizar()
        if agora - self._placas_em >= 10:  # a rede pode mudar (Wi-Fi, VPN, cabo)
            self._placas_em = agora
            self.rede.placas = placas()
        self.rede.visivel = self.janela.isVisible() or self.pet.isVisible()
        self.salvar()

    def salvar(self) -> None:
        texto = json.dumps(self.prefs, sort_keys=True)
        if texto == self._salvo:
            return
        try:
            temporario = self.arquivo.with_suffix(".tmp")
            temporario.write_text(texto, encoding="utf-8")
            temporario.replace(self.arquivo)
            self._salvo = texto
        except OSError:
            pass  # tenta de novo no próximo segundo

    def _mostrar_atualizacao(self) -> None:
        a = self.janela.ajustes
        a.atualizacao.setText(self.atualizador.texto)
        a.botao_atualizar.setText(self.atualizador.botao or "Aguarde…")
        a.botao_atualizar.setEnabled(bool(self.atualizador.botao))

    def _instalar(self, caminho: str) -> None:
        if QProcess.startDetached(caminho, ["/SILENT"]):
            self.sair()
        else:
            self.atualizador.mudou.emit("Não deu para abrir o instalador.", "Baixar e instalar")

    def exportar_pdf(self) -> None:
        nome = f"nobreak-{time.strftime('%Y-%m-%d')}.pdf"
        caminho, _ = QFileDialog.getSaveFileName(self.janela, "Salvar relatório",
                                                 str(Path.home() / nome), "PDF (*.pdf)")
        if not caminho:
            return
        try:
            relatorio.gerar(caminho, self.estado, logo.imagem(128))
        except OSError as erro:
            QMessageBox.warning(self.janela, "EnergyFlow", f"Não deu para salvar: {erro}")
            return
        QDesktopServices.openUrl(QUrl.fromLocalFile(caminho))

    def atualizar(self) -> None:
        e = self.estado
        self.janela.atualizar()
        self.pet.mascote.definir(e.porcento, e.conectado, humor_de(e), self.prefs["limite"], e.fluxo())
        texto = (f"EnergyFlow · {e.porcento}% · {e.volts:.2f} V · {e.nome()}" if e.conectado
                 else "EnergyFlow · sem conexão com o ESP32")
        self.bandeja.setToolTip(texto)
        m = self.pet.mascote
        chave = (e.porcento, m.cor.name()) if e.conectado else None
        if chave != self._icone_atual:
            self._icone_atual = chave
            self.bandeja.setIcon(icone_bandeja(chave[0], m.cor) if chave else logo.icone())

    def avisar(self, tipo: int) -> None:
        textos = {
            eventos.QUEDA: ("av_energia", "Possível falta de energia",
                            f"O roteador parece estar na bateria: {self.real.porcento}%"),
            eventos.VOLTOU: ("av_energia", "Energia voltou", "A bateria parece estar carregando"),
            eventos.CHEIA: ("av_cheia", "Bateria carregada", "Carga completa"),
            eventos.BAIXA: ("av_baixa", "Bateria baixa", f"Restam {self.real.porcento}% no nobreak"),
            eventos.SEM_SINAL: ("av_sinal", "Nobreak sem sinal",
                                "Ele desligou ou o computador saiu do Wi-Fi de casa"),
        }
        if tipo in textos and self.prefs["alertas"] and self.prefs.get(textos[tipo][0], True):
            self.notificar(textos[tipo][1], textos[tipo][2])

    def notificar(self, titulo: str, texto: str) -> None:
        """Aviso próprio, por cima de tudo; o do Windows se você preferir ou em tela cheia exclusiva."""
        if self.prefs["aviso_proprio"] and not tela_cheia_exclusiva():
            e = self.estado
            self.avisos.mostrar(titulo, texto, self.prefs["modelo"], e.porcento, humor_de(e),
                                self.prefs["limite"], e.fluxo())
        else:
            self.bandeja.showMessage(titulo, texto, logo.icone(), 8000)

    # ------------------------------------------------------------ ações

    def _remontar(self) -> None:
        self.janela.montar(self.estado, self.estado is not self.real)
        self._mostrar_atualizacao()

    def mudou(self, o_que: str) -> None:
        if o_que == "sair":
            self.sair()
        elif o_que == "testar":
            self.notificar("Teste do EnergyFlow", "Se apareceu, os alertas funcionam neste computador.")
        elif o_que == "pdf":
            self.exportar_pdf()
        elif o_que == "atualizar":
            self.atualizador.agir()
        elif o_que == "procurar":
            self.janela.ajustes.busca.setText("Procurando…")
            self.rede.procurar()
        elif o_que == "demo":
            self.demonstracao(self.estado is self.real)
        elif o_que.count(".") == 3:  # IP digitado na tela de procurar
            self.prefs["ip"] = o_que
            self.rede.acordar.set()
        elif o_que == "tema":
            self.aplicar_tema()
            self._remontar()
        elif o_que == "modelo":
            self.janela.setWindowIcon(logo.icone())
            self._icone_atual = -1
            self.pet.aplicar()
            self._remontar()
        elif o_que.startswith("pet"):
            self.acao_pet.setChecked(self.prefs["pet"])
            self.pet.aplicar()
            if o_que in ("pet_parado", "pet_seguir"):
                self._remontar()
        elif o_que == "ip":
            self.rede.acordar.set()
        elif o_que == "historico":
            self.estado.versao += 1
        self.atualizar()
        self.salvar()

    def demonstracao(self, ligar: bool) -> None:
        """Dados de exemplo em um histórico separado, só na memória."""
        if ligar:
            banco = Banco(":memory:")
            demo.preencher(banco, int(time.time()))
            self.estado = Estado(banco, self.prefs)
            self.estado.demo = True
            self._inicio_demo = time.monotonic()
            self.estado.aplicar_demo(0)
        else:
            self.estado.banco.fechar()
            self.estado = self.real
        self.rede.pausada = ligar
        self.janela.aba = 0
        self.janela.montar(self.estado, ligar)
        self._mostrar_atualizacao()

    def opcoes_do_pet(self, chave: str = "pet") -> None:
        self.acao_pet.setChecked(self.prefs["pet"])
        if chave == "pet_raio":  # só a barra muda: recriar a tela engasgaria a roda
            self.janela.ajustes.tamanho_mudou(self.prefs["pet_raio"])
        else:
            self._remontar()
        self.atualizar()
        self.salvar()

    def _pet_pela_bandeja(self, ligado: bool) -> None:
        self.prefs["pet"] = ligado
        self.pet.aplicar()
        self.opcoes_do_pet()

    def aplicar_tema(self) -> None:
        escolha = self.prefs["tema"]
        # a barra de título do Windows acompanha o tema
        esquema = (Qt.ColorScheme.Light, Qt.ColorScheme.Dark, Qt.ColorScheme.Unknown)[max(0, min(2, escolha))]
        self.app.styleHints().setColorScheme(esquema)
        if escolha == 2:
            tema.usar(self.app.styleHints().colorScheme() == Qt.ColorScheme.Light)
        else:
            tema.usar(escolha == 0)

    def _tema_do_windows(self) -> None:
        if self.prefs["tema"] == 2:
            self.mudou("tema")

    def _clicou_na_bandeja(self, motivo) -> None:
        if motivo in (QSystemTrayIcon.ActivationReason.Trigger, QSystemTrayIcon.ActivationReason.DoubleClick):
            self.mostrar()

    def mostrar(self) -> None:
        self.janela.showNormal()
        self.janela.raise_()
        self.janela.activateWindow()

    def sair(self) -> None:
        self.real.salvar_minuto()
        self.salvar()
        self.rede.parar()
        self.pet.hide()
        self.avisos.fechar_tudo()
        self.bandeja.hide()
        self.app.quit()


def registrar(pasta: Path) -> None:
    """Erros vão para um arquivo: o programa não tem console."""
    arquivo = pasta / "energyflow.log"
    try:
        if arquivo.exists() and arquivo.stat().st_size > 500_000:
            arquivo.unlink()
        saida = open(arquivo, "a", encoding="utf-8", buffering=1)
    except OSError:
        return

    def anotar(tipo, valor, rastro) -> None:
        saida.write(time.strftime("%d/%m %H:%M:%S\n"))
        traceback.print_exception(tipo, valor, rastro, file=saida)

    sys.excepthook = anotar
    threading.excepthook = lambda e: anotar(e.exc_type, e.exc_value, e.exc_traceback)
    saida.write(f"{time.strftime('%d/%m %H:%M:%S')} iniciando {__version__}\n")


def principal(argv: list[str] | None = None) -> int:
    argv = sys.argv if argv is None else argv
    app = QApplication(argv)
    app.setApplicationName("EnergyFlow")
    app.setStyle("Fusion")
    app.setQuitOnLastWindowClosed(False)

    outra = QLocalSocket()
    outra.connectToServer(_INSTANCIA)
    if outra.waitForConnected(300):  # já está aberto: só mostra a janela
        outra.write(b"mostrar")
        outra.waitForBytesWritten(300)
        return 0
    servidor = QLocalServer()
    QLocalServer.removeServer(_INSTANCIA)
    servidor.listen(_INSTANCIA)

    windows.relogio_fino()
    tema.carregar_fontes()
    pasta = pasta_dos_dados()
    registrar(pasta)
    programa = Programa(app, pasta)
    servidor.newConnection.connect(lambda: (servidor.nextPendingConnection(), programa.mostrar()))
    if "--bandeja" not in argv or not QSystemTrayIcon.isSystemTrayAvailable():
        programa.mostrar()
    with open(pasta / "energyflow.log", "a", encoding="utf-8") as saida:
        saida.write("pronto\n")
    return app.exec()

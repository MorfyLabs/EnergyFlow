"""A janela: lateral e as telas Início, Gráficos, Eventos, Ajustes e Procurando."""

from __future__ import annotations

import time

from PySide6.QtCore import QPoint, QRect, Qt, QTimer, Signal
from PySide6.QtGui import QColor, QDesktopServices, QPainter, QPixmap
from PySide6.QtWidgets import (QAbstractButton, QButtonGroup, QFileDialog, QFrame, QGridLayout,
                               QHBoxLayout, QLabel, QLineEdit, QMessageBox, QPushButton,
                               QScrollArea, QSlider, QStackedWidget, QVBoxLayout, QWidget)
from PySide6.QtCore import QRectF, QUrl

from .. import __version__, windows
from ..nucleo import eventos
from ..nucleo.detector import CARREGANDO, DESCARREGANDO, porcentagem
from ..nucleo.eixo import DIA
from ..nucleo.estado import Estado, duracao
from . import anima, logo, tema
from .graficos import Grafico, fuso
from .mascote import (ATENTO, DORMINDO, ESPECIAIS, FELIZ, MODELOS, PREOCUPADO, MascoteWidget)
from .mascote import CARREGANDO as HUMOR_CARREGANDO
from .pet import MAIOR, MENOR


def folha() -> str:
    c, t = tema.css, tema
    return f"""
* {{ font-family: '{t.FAMILIA}'; font-size: 14px; color: {c(t.BRANCO)}; }}
QFrame#cartao {{ background: {c(t.CARTAO)}; border: 1px solid {c(t.BORDA)}; border-radius: 22px; }}
QFrame#cartao QLabel, QScrollArea, QWidget#rolagem, QStackedWidget, QLabel {{ background: transparent; border: 0; }}
QLabel#titulo {{ font-size: 28px; font-weight: 600; }}
QLabel#grande {{ font-size: 26px; font-weight: 600; }}
QLabel#secao {{ font-size: 16px; font-weight: 600; }}
QLabel#suave {{ color: {c(t.SUAVE)}; }}
QLabel#fraco {{ color: {c(t.FRACO)}; font-size: 12px; }}
QPushButton {{ background: {c(t.alfa(t.TINTA, 16))}; border: 1px solid {c(t.BORDA)}; border-radius: 14px; padding: 8px 16px; }}
QPushButton:hover {{ background: {c(t.alfa(t.TINTA, 34))}; }}
QPushButton:checked {{ background: {c(t.alfa(t.AZUL, 70))}; border-color: {c(t.AZUL)}; font-weight: 600; }}
QPushButton#menu {{ text-align: left; background: transparent; border: 0; padding: 11px 14px; color: {c(t.SUAVE)}; font-size: 15px; }}
QPushButton#menu:checked {{ background: {c(t.alfa(t.AZUL, 46))}; color: {c(t.BRANCO)}; }}
QPushButton#modelo {{ padding: 6px; }}
QLineEdit {{ background: {c(t.alfa(t.TINTA, 12))}; border: 1px solid {c(t.BORDA)}; border-radius: 12px; padding: 8px 12px; }}
QScrollArea {{ border: 0; }}
QSlider::groove:horizontal {{ height: 6px; border-radius: 3px; background: {c(t.alfa(t.TINTA, 40))}; }}
QSlider::sub-page:horizontal {{ border-radius: 3px; background: {c(t.VERDE)}; }}
QSlider::handle:horizontal {{ width: 18px; margin: -6px 0; border-radius: 9px; background: white; }}
QScrollBar:vertical {{ background: transparent; width: 10px; }}
QScrollBar::handle:vertical {{ background: {c(t.alfa(t.TINTA, 40))}; border-radius: 4px; min-height: 30px; }}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{ height: 0; }}
QMenu {{ background: {c(t.FUNDO)}; border: 1px solid {c(t.BORDA)}; padding: 6px; }}
QMenu::item {{ padding: 7px 24px; border-radius: 8px; }}
QMenu::item:selected {{ background: {c(t.alfa(t.AZUL, 60))}; }}
QToolTip {{ background: {c(t.FUNDO)}; color: {c(t.BRANCO)}; border: 1px solid {c(t.BORDA)}; }}
"""


def rotulo(texto: str, nome: str = "", quebra: bool = False) -> QLabel:
    r = QLabel(texto)
    r.setObjectName(nome)
    r.setWordWrap(quebra)
    return r


class Cartao(QFrame):
    def __init__(self, titulo: str = "") -> None:
        super().__init__()
        self.setObjectName("cartao")
        self.corpo = QVBoxLayout(self)
        self.corpo.setContentsMargins(20, 16, 20, 16)
        self.corpo.setSpacing(8)
        if titulo:
            self.corpo.addWidget(rotulo(titulo, "secao"))


class Barra(QSlider):
    """A roda do mouse rola a tela em vez de mexer na barra."""

    def wheelEvent(self, e) -> None:
        e.ignore()


class Chave(QAbstractButton):
    """Liga/desliga como no celular."""

    def __init__(self, ligada: bool, ao_mudar) -> None:
        super().__init__()
        self.setCheckable(True)
        self.setChecked(ligada)
        self.setFixedSize(46, 26)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.clicked.connect(ao_mudar)
        self._posicao = 1.0 if ligada else 0.0
        self.toggled.connect(lambda v: anima.animar(self, self._posicao, float(v), 180, self._andar))

    def _andar(self, v: float) -> None:
        self._posicao = v
        self.update()

    def paintEvent(self, e) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        p.setPen(Qt.PenStyle.NoPen)
        f, fora = self._posicao, tema.alfa(tema.TINTA, 50)
        p.setBrush(QColor(*(int(a + (b - a) * f) for a, b in zip(fora.getRgb(), tema.VERDE.getRgb()))))
        p.drawRoundedRect(QRectF(0, 0, 46, 26), 13, 13)
        p.setBrush(Qt.GlobalColor.white)
        p.drawEllipse(QRectF(3 + 20 * f, 3, 20, 20))


def linha_chave(corpo, texto: str, detalhe: str, ligada: bool, ao_mudar) -> Chave:
    linha = QHBoxLayout()
    textos = QVBoxLayout()
    textos.setSpacing(0)
    textos.addWidget(rotulo(texto))
    if detalhe:
        textos.addWidget(rotulo(detalhe, "fraco", True))
    linha.addLayout(textos, 1)
    chave = Chave(ligada, ao_mudar)
    chave.setAccessibleName(texto)
    linha.addWidget(chave)
    corpo.addLayout(linha)
    return chave


def escolhas(nomes, atual: int, ao_escolher) -> QHBoxLayout:
    linha = QHBoxLayout()
    linha.setSpacing(6)
    grupo = QButtonGroup(linha)
    for i, nome in enumerate(nomes):
        b = QPushButton(nome)
        b.setCheckable(True)
        b.setChecked(i == atual)
        b.clicked.connect(lambda _=False, i=i: ao_escolher(i))
        grupo.addButton(b)
        linha.addWidget(b)
    linha.addStretch(1)
    return linha


class Rolagem(QScrollArea):
    """Rola deslizando em vez de pular."""

    _destino = 0
    _anim = None

    def wheelEvent(self, e) -> None:
        barra, delta = self.verticalScrollBar(), e.angleDelta().y()
        if not delta or e.pixelDelta().y():  # touchpad já é suave
            return super().wheelEvent(e)
        parado = self._anim is None
        base = barra.value() if parado else self._destino
        self._destino = max(barra.minimum(), min(barra.maximum(), base - delta))
        if not parado:
            self._anim.stop()
        self._anim = anima.animar(self, barra.value(), self._destino, 220,
                                  lambda v: barra.setValue(round(v)), self._parou)
        e.accept()

    def _parou(self) -> None:
        self._anim = None


def rolagem(conteudo: QWidget) -> QScrollArea:
    area = Rolagem()
    area.setWidgetResizable(True)
    area.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
    conteudo.setObjectName("rolagem")
    area.setWidget(conteudo)
    area.viewport().setAutoFillBackground(False)
    return area


def humor_de(estado: Estado) -> int:
    limite = estado.prefs.get("limite", 20)
    if not estado.conectado:
        return DORMINDO
    if estado.modo == CARREGANDO and not estado.cheia:
        return HUMOR_CARREGANDO
    if estado.porcento <= limite and not estado.cheia:
        return PREOCUPADO
    return ATENTO if estado.modo == DESCARREGANDO else FELIZ


def cor_do_estado(estado: Estado):
    if not estado.conectado:
        return tema.SUAVE
    if estado.porcento <= estado.prefs.get("limite", 20) and not estado.cheia:
        return tema.VERMELHO
    if estado.modo == CARREGANDO and not estado.cheia:
        return tema.AZUL
    return tema.AMARELO if estado.modo == DESCARREGANDO else tema.VERDE


class Inicio(QWidget):
    def __init__(self, estado: Estado) -> None:
        super().__init__()
        self.estado = estado
        tudo = QHBoxLayout(self)
        tudo.setContentsMargins(0, 0, 0, 0)
        esquerda = QVBoxLayout()
        self.medidor = MascoteWidget(estado.prefs.get("modelo", 0))
        self.medidor.setMinimumSize(320, 300)
        esquerda.addWidget(self.medidor, 1)
        situacao = Cartao()
        self.nome = rotulo("", "grande")
        self.detalhe = rotulo("", "suave", True)
        situacao.corpo.addWidget(self.nome)
        situacao.corpo.addWidget(self.detalhe)
        esquerda.addWidget(situacao)
        tudo.addLayout(esquerda, 4)

        direita = QVBoxLayout()
        grade = QGridLayout()
        self.valores = []
        for i, titulo in enumerate(("Tensão do pack", "Por célula", "Autonomia", "Energia", "Nível",
                                    "Ligado há")):
            c = Cartao()
            c.corpo.addWidget(rotulo(titulo, "fraco"))
            v = rotulo("--", "grande")
            c.corpo.addWidget(v)
            self.valores.append(v)
            grade.addWidget(c, i // 3, i % 3)
        direita.addLayout(grade)
        self.graficos = []
        for titulo, periodo in (("Última hora", 3600), ("Hoje", DIA)):
            c = Cartao(titulo)
            g = Grafico(periodo)
            c.corpo.addWidget(g, 1)
            self.graficos.append(g)
            direita.addWidget(c, 1)
        self.base = rotulo("", "fraco")
        direita.addWidget(self.base)
        tudo.addLayout(direita, 6)

    def atualizar(self, carregar: bool) -> None:
        e = self.estado
        ok = e.conectado
        m = self.medidor.mascote
        m.definir(e.porcento, ok, humor_de(e), e.prefs.get("limite", 20), e.fluxo())
        self.medidor.update()
        self.nome.setText(e.nome())
        self.nome.setStyleSheet(f"color: {tema.css(cor_do_estado(e))}")
        self.detalhe.setText(e.explicacao())
        minutos = e.autonomia_minutos()
        u = e.uptime
        ligado = f"{u // 86400}d {u % 86400 // 3600}h" if u >= 86400 else \
            f"{u // 3600}h {u % 3600 // 60}m" if u >= 3600 else f"{u // 60} min"
        for v, texto in zip(self.valores, (
                f"{e.volts:.2f} V", f"{e.volts / 3:.2f} V", f"{minutos // 60}h {minutos % 60}m",
                e.energia(), e.nivel(), ligado)):
            v.setText(texto.replace(".", ",") if ok else "--")
        self.base.setText(f"Autonomia estimada com {e.prefs.get('mah', 2500)} mAh e "
                          f"{e.prefs.get('watts', 8)} W")
        if carregar:
            for g in self.graficos:
                g.carregar(e.banco, e.na_bateria())


class Graficos(QWidget):
    PERIODOS = (("1 hora", 3600), ("24 horas", DIA), ("7 dias", 7 * DIA), ("30 dias", 30 * DIA),
                ("Tudo", 0))

    def __init__(self, estado: Estado) -> None:
        super().__init__()
        self.estado = estado
        tudo = QVBoxLayout(self)
        tudo.setContentsMargins(0, 0, 0, 0)
        topo = QHBoxLayout()
        topo.addLayout(escolhas([n for n, _ in self.PERIODOS], 1, self._periodo), 1)
        topo.addLayout(escolhas(("Tensão", "Carga"), 0, self._tipo))
        tudo.addLayout(topo)
        c = Cartao()
        self.grafico = Grafico(DIA, navegavel=True)
        self._depois = QTimer(self)
        self._depois.setSingleShot(True)
        self._depois.timeout.connect(lambda: self.atualizar(resumo=False))
        # consulta de novo quando o movimento para: enquanto move, só redesenha
        self.grafico.navegou.connect(lambda: self._depois.start(120))
        c.corpo.addWidget(self.grafico, 1)
        c.corpo.addWidget(rotulo("Roda do mouse: zoom. Arraste para andar no tempo. "
                                 "Faixa amarela: na bateria.", "fraco"))
        tudo.addWidget(c, 3)
        grade = QGridLayout()
        self.numeros = []
        for i, titulo in enumerate(("Média", "Mínima", "Máxima", "Na bateria", "Quedas", "Menor carga")):
            cartao = Cartao()
            cartao.corpo.addWidget(rotulo(titulo, "fraco"))
            v = rotulo("--", "grande")
            cartao.corpo.addWidget(v)
            self.numeros.append(v)
            grade.addWidget(cartao, 0, i)
        tudo.addLayout(grade)
        dias = Cartao("Últimos 7 dias")
        self.dias = QGridLayout()
        dias.corpo.addLayout(self.dias)
        tudo.addWidget(dias, 2)

    def _periodo(self, i: int) -> None:
        self.grafico.periodo_novo(self.PERIODOS[i][1])
        self.atualizar(resumo=False)

    def _tipo(self, i: int) -> None:
        self.grafico.carga = bool(i)
        self.grafico.update()

    def atualizar(self, resumo: bool = True) -> None:
        e, g = self.estado, self.grafico
        g.carregar(e.banco, e.na_bateria())
        agora = int(time.time())
        de, ate = g.inicio, g.inicio + g.duracao
        visiveis = g.visiveis()
        intervalos = g.faixas
        if visiveis:
            media = sum(p.med for p in visiveis) / len(visiveis) / 1000
            menor = min(p.min for p in visiveis) / 1000
            maior = max(p.max for p in visiveis) / 1000
            textos = [f"{media:.2f} V", f"{menor:.2f} V", f"{maior:.2f} V"]
        else:
            textos, menor = ["--"] * 3, None
        textos.append(duracao(eventos.somar(intervalos, de, ate)))
        textos.append(str(eventos.quedas(e.banco.eventos_desde(de), de, ate + 1)))
        textos.append("--" if menor is None else f"{porcentagem(menor)}%")
        for rot, texto in zip(self.numeros, textos):
            rot.setText(texto.replace(".", ","))
        if resumo:
            self._resumo(agora)

    def _resumo(self, agora: int) -> None:
        while self.dias.count():
            self.dias.takeAt(0).widget().deleteLater()
        for coluna, titulo in enumerate(("Dia", "Média", "Menor carga", "Quedas", "Na bateria")):
            self.dias.addWidget(rotulo(titulo, "fraco"), 0, coluna)
        e = self.estado
        hoje = (agora + fuso()) // DIA * DIA - fuso()
        lista = e.banco.eventos_desde(hoje - 14 * DIA)
        intervalos = eventos.na_bateria(lista, agora, e.na_bateria())
        for i in range(7):
            de = hoje - i * DIA
            pontos = e.banco.agrupado(de, de + DIA, DIA, fuso())
            if not pontos:
                continue
            p = pontos[0]
            nome = "Hoje" if i == 0 else "Ontem" if i == 1 else time.strftime("%d/%m", time.localtime(de))
            for coluna, texto in enumerate((
                    nome, f"{p.med / 1000:.2f} V".replace(".", ","), f"{porcentagem(p.min / 1000)}%",
                    str(eventos.quedas(lista, de, de + DIA)),
                    duracao(eventos.somar(intervalos, de, de + DIA)))):
                self.dias.addWidget(rotulo(texto), i + 1, coluna)


class Eventos(QWidget):
    TEXTOS = {eventos.QUEDA: ("Caiu a energia", "AMARELO"), eventos.VOLTOU: ("A energia voltou", "VERDE"),
              eventos.CHEIA: ("Bateria carregada", "VERDE"), eventos.BAIXA: ("Bateria baixa", "VERMELHO"),
              eventos.SEM_SINAL: ("Perdeu o sinal do nobreak", "SUAVE"),
              eventos.SINAL: ("O sinal voltou", "AZUL")}

    def __init__(self, estado: Estado) -> None:
        super().__init__()
        self.estado = estado
        tudo = QVBoxLayout(self)
        tudo.setContentsMargins(0, 0, 0, 0)
        grade = QHBoxLayout()
        self.numeros = []
        for titulo in ("Quedas em 7 dias", "Tempo na bateria", "Maior queda"):
            c = Cartao()
            c.corpo.addWidget(rotulo(titulo, "fraco"))
            v = rotulo("--", "grande")
            c.corpo.addWidget(v)
            self.numeros.append(v)
            grade.addWidget(c)
        tudo.addLayout(grade)
        c = Cartao()
        dentro = QWidget()
        self.lista = QVBoxLayout(dentro)
        c.corpo.addWidget(rolagem(dentro))
        tudo.addWidget(c, 1)

    def atualizar(self) -> None:
        e, agora = self.estado, int(time.time())
        semana = e.banco.eventos_desde(agora - 7 * DIA)
        intervalos = eventos.na_bateria(semana, agora, e.na_bateria())
        self.numeros[0].setText(str(eventos.quedas(semana, agora - 7 * DIA, agora + 1)))
        self.numeros[1].setText(duracao(eventos.somar(intervalos, agora - 7 * DIA, agora)))
        self.numeros[2].setText(duracao(max((f - i for i, f in intervalos), default=0)))
        while self.lista.count():
            item = self.lista.takeAt(0)
            if item.widget():
                item.widget().deleteLater()
        todos = e.banco.ultimos_eventos(200)
        if not todos:
            self.lista.addWidget(rotulo("Nada por aqui ainda.", "suave"))
        for ev in reversed(todos):
            texto, cor = self.TEXTOS[ev.tipo]
            linha = QLabel(f"<span style='color:{getattr(tema, cor).name()}'>●</span>&nbsp;&nbsp;{texto}"
                           f"&nbsp;&nbsp;<span style='color:{tema.FRACO.name()}'>"
                           f"{time.strftime('%d/%m/%Y %H:%M', time.localtime(ev.t))}"
                           f"{f' · {ev.mv / 1000:.2f} V' if ev.mv else ''}</span>")
            self.lista.addWidget(linha)
        self.lista.addStretch(1)


class Ajustes(QWidget):
    mudou = Signal(str)  # nome do que mudou

    def __init__(self, estado: Estado, demo: bool) -> None:
        super().__init__()
        self.estado = estado
        prefs = estado.prefs
        fora = QVBoxLayout(self)
        fora.setContentsMargins(0, 0, 0, 0)
        dentro = QWidget()
        colunas = QHBoxLayout(dentro)
        colunas.setContentsMargins(0, 0, 8, 0)
        esquerda, direita = QVBoxLayout(), QVBoxLayout()
        colunas.addLayout(esquerda, 1)
        colunas.addLayout(direita, 1)
        self.area = rolagem(dentro)
        fora.addWidget(self.area)

        c = Cartao("Aparência")
        c.corpo.addLayout(escolhas(("Claro", "Escuro", "Automático"), prefs.get("tema", 1),
                                   lambda i: self._por("tema", i)))
        c.corpo.addWidget(rotulo("Mascote", "fraco"))
        grade = QGridLayout()
        grupo = QButtonGroup(self)
        for i, nome in enumerate(MODELOS):
            b = QPushButton()
            b.setObjectName("modelo")
            b.setCheckable(True)
            b.setChecked(i == prefs.get("modelo", 0))
            b.setFixedSize(88, 96)
            b.setToolTip(f"{nome}: {ESPECIAIS[i]}")
            b.setAccessibleName(nome)
            dentro_b = QVBoxLayout(b)
            dentro_b.setContentsMargins(2, 2, 2, 4)
            mini = MascoteWidget(i, parado=True)
            mini.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents)
            mini.mascote.definir(72, True, FELIZ, 20, 0)
            dentro_b.addWidget(mini, 1)
            legenda = rotulo(nome, "fraco")
            legenda.setAlignment(Qt.AlignmentFlag.AlignCenter)
            dentro_b.addWidget(legenda)
            b.clicked.connect(lambda _=False, i=i: self._por("modelo", i))
            grupo.addButton(b)
            grade.addWidget(b, i // 4, i % 4)
        c.corpo.addLayout(grade)
        c.corpo.addWidget(rotulo(f"Especial: {ESPECIAIS[prefs.get('modelo', 0)]}. Clique nele para ver.",
                                 "fraco", True))
        esquerda.addWidget(c)

        c = Cartao("Mascote na área de trabalho")
        linha_chave(c.corpo, "Soltar o mascote", "Ele anda pela tela e você arrasta para onde quiser.",
                    prefs.get("pet", False), lambda v: self._por("pet", v))
        c.corpo.addWidget(rotulo("Onde ele fica", "fraco"))
        c.corpo.addLayout(escolhas(("Só na área de trabalho", "Por cima dos programas"),
                                   int(prefs.get("pet_por_cima", True)),
                                   lambda i: self._por("pet_por_cima", bool(i))))
        c.corpo.addWidget(rotulo("Tamanho (ou gire a roda do mouse em cima dele)", "fraco"))
        barra = self.barra_tamanho = Barra(Qt.Orientation.Horizontal)
        barra.setRange(MENOR, MAIOR)
        barra.setValue(prefs.get("pet_raio", 60))
        barra.setAccessibleName("Tamanho do mascote solto")
        barra.valueChanged.connect(lambda v: self._por("pet_raio", v))
        c.corpo.addWidget(barra)
        linha_chave(c.corpo, "Ficar parado", "", prefs.get("pet_parado", False),
                    lambda v: self._por("pet_parado", v))
        linha_chave(c.corpo, "Seguir o mouse", "", prefs.get("pet_seguir", False),
                    lambda v: self._por("pet_seguir", v))
        c.corpo.addWidget(rotulo("Com jogo (ou vídeo) em tela cheia ele se esconde sozinho.", "fraco", True))
        esquerda.addWidget(c)
        esquerda.addStretch(1)

        c = Cartao("No computador")
        linha_chave(c.corpo, "Iniciar com o Windows", "Abre já na bandeja", windows.inicia_com_o_windows(),
                    windows.iniciar_com_o_windows)
        linha_chave(c.corpo, "Continuar na bandeja ao fechar", "Para os alertas continuarem",
                    prefs.get("bandeja", True), lambda v: self._por("bandeja", v))
        linha_chave(c.corpo, "Alertas no computador", "", prefs.get("alertas", True),
                    lambda v: self._por("alertas", v))
        c.corpo.addWidget(rotulo("Estilo do aviso", "fraco"))
        c.corpo.addLayout(escolhas(("Do Windows", "Do EnergyFlow"), int(prefs.get("aviso_proprio", True)),
                                   lambda i: self._por("aviso_proprio", bool(i))))
        for chave, texto in (("av_energia", "Queda e volta de energia"), ("av_cheia", "Bateria carregada"),
                             ("av_baixa", "Bateria baixa"), ("av_sinal", "Nobreak sem sinal")):
            linha_chave(c.corpo, texto, "", prefs.get(chave, True), lambda v, k=chave: self._por(k, v))
        self._botao(c.corpo, "Testar notificação", "testar")
        direita.addWidget(c)

        c = Cartao("Nobreak")
        for chave, texto, menor, maior in (("ip", "IP do ESP32 (vazio = procurar sozinho)", 0, 0),
                                           ("mah", "Capacidade das baterias (mAh)", 100, 100000),
                                           ("watts", "Consumo do roteador (W)", 1, 500),
                                           ("limite", "Avisar bateria baixa em (%)", 5, 90)):
            c.corpo.addWidget(rotulo(texto, "fraco"))
            campo = QLineEdit(str(prefs.get(chave, "")))
            campo.setAccessibleName(texto)
            campo.editingFinished.connect(lambda k=chave, f=campo, a=menor, b=maior: self._campo(k, f, a, b))
            c.corpo.addWidget(campo)
        self._botao(c.corpo, "Procurar o ESP32 agora", "procurar")
        self.busca = rotulo("", "fraco", True)
        c.corpo.addWidget(self.busca)
        direita.addWidget(c)

        c = Cartao("Histórico")
        linha = QHBoxLayout()
        for texto, acao in (("Relatório PDF", lambda: self.mudou.emit("pdf")), ("Planilha CSV", self._exportar), ("Apagar eventos", self._apagar_eventos),
                            ("Apagar histórico", self._apagar_historico)):
            b = QPushButton(texto)
            b.clicked.connect(acao)
            linha.addWidget(b)
        c.corpo.addLayout(linha)
        direita.addWidget(c)

        c = Cartao("Demonstração")
        linha_chave(c.corpo, "Dados de exemplo", "Para ver o app sem o ESP32. O histórico real não muda.",
                    demo, lambda v: self.mudou.emit("demo"))
        direita.addWidget(c)

        c = Cartao("Sobre")
        c.corpo.addWidget(rotulo(f"EnergyFlow para Windows {__version__} · © 2026 MorfyLabs", "suave"))
        self.atualizacao = rotulo("", "fraco", True)
        c.corpo.addWidget(self.atualizacao)
        self.botao_atualizar = QPushButton("Procurar atualização")
        self.botao_atualizar.clicked.connect(lambda: self.mudou.emit("atualizar"))
        c.corpo.addWidget(self.botao_atualizar)
        b = QPushButton("Ver versões no GitHub")
        b.clicked.connect(lambda: QDesktopServices.openUrl(
            QUrl("https://github.com/MorfyLabs/EnergyFlow/releases")))
        c.corpo.addWidget(b)
        direita.addWidget(c)
        direita.addStretch(1)

    def tamanho_mudou(self, raio: int) -> None:
        self.barra_tamanho.blockSignals(True)
        self.barra_tamanho.setValue(raio)
        self.barra_tamanho.blockSignals(False)

    def posicao(self) -> int:
        return self.area.verticalScrollBar().value()

    def rolar(self, onde: int) -> None:
        self.area.verticalScrollBar().setValue(onde)

    def _botao(self, corpo, texto: str, acao: str) -> None:
        b = QPushButton(texto)
        b.clicked.connect(lambda: self.mudou.emit(acao))
        corpo.addWidget(b)

    def _por(self, chave: str, valor) -> None:
        self.estado.prefs[chave] = valor
        if chave in ("pet_parado", "pet_seguir") and valor:
            self.estado.prefs["pet_seguir" if chave == "pet_parado" else "pet_parado"] = False
        self.mudou.emit(chave)

    def _campo(self, chave: str, campo: QLineEdit, menor: int, maior: int) -> None:
        texto = campo.text().strip()
        if chave == "ip":
            partes = texto.split(".")
            valido = not texto or (len(partes) == 4 and all(p.isdigit() and int(p) < 256 for p in partes))
            valor = texto
        else:
            valido = texto.isdigit() and menor <= int(texto) <= maior
            valor = int(texto) if valido else 0
        if not valido:
            campo.setText(str(self.estado.prefs.get(chave, "")))
        elif valor != self.estado.prefs.get(chave):
            self._por(chave, valor)

    def _exportar(self) -> None:
        caminho, _ = QFileDialog.getSaveFileName(self, "Exportar histórico", "nobreak.csv", "CSV (*.csv)")
        if not caminho:
            return
        try:
            with open(caminho, "w", encoding="utf-8-sig") as saida:
                self.estado.banco.exportar(saida)
        except OSError as erro:
            QMessageBox.warning(self, "EnergyFlow", f"Não deu para salvar: {erro}")

    def _confirmar(self, pergunta: str) -> bool:
        return QMessageBox.question(self, "EnergyFlow", pergunta) == QMessageBox.StandardButton.Yes

    def _apagar_eventos(self) -> None:
        if self._confirmar("Apagar todos os eventos?"):
            self.estado.banco.apagar_eventos()
            self.mudou.emit("historico")

    def _apagar_historico(self) -> None:
        if self._confirmar("Apagar todo o histórico de tensão?"):
            self.estado.banco.apagar_historico()
            self.mudou.emit("historico")


class Procurando(QWidget):
    escolha = Signal(str)  # "procurar", "demo" ou o IP digitado

    def __init__(self, modelo: int) -> None:
        super().__init__()
        tudo = QVBoxLayout(self)
        tudo.addStretch(1)
        self.medidor = MascoteWidget(modelo)
        self.medidor.setFixedSize(280, 260)
        tudo.addWidget(self.medidor, 0, Qt.AlignmentFlag.AlignHCenter)
        for texto, nome in (("Procurando o nobreak…", "titulo"),
                            ("Deixe o computador na mesma rede Wi-Fi do ESP32. A busca é automática.", "suave")):
            r = rotulo(texto, nome)
            r.setAlignment(Qt.AlignmentFlag.AlignCenter)
            tudo.addWidget(r)
        linha = QHBoxLayout()
        linha.addStretch(1)
        self.ip = QLineEdit()
        self.ip.setPlaceholderText("Ou digite o IP (ex.: 192.168.0.42)")
        self.ip.setFixedWidth(260)
        self.ip.returnPressed.connect(self._conectar)
        linha.addWidget(self.ip)
        for texto, acao in (("Conectar", self._conectar),
                            ("Ver com dados de exemplo", lambda: self.escolha.emit("demo"))):
            b = QPushButton(texto)
            b.clicked.connect(acao)
            linha.addWidget(b)
        linha.addStretch(1)
        tudo.addLayout(linha)
        tudo.addStretch(1)

    def _conectar(self) -> None:
        partes = self.ip.text().strip().split(".")
        if len(partes) == 4 and all(p.isdigit() and int(p) < 256 for p in partes):
            self.escolha.emit(".".join(partes))


class Veu(QWidget):
    foto: QPixmap
    _quanto = 1.0

    def __init__(self, pai: QWidget) -> None:
        super().__init__(pai)
        self.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents)

    def opacidade(self, v: float) -> None:
        self._quanto = v
        self.update()

    def paintEvent(self, e) -> None:
        p = QPainter(self)
        p.setOpacity(self._quanto)
        p.drawPixmap(self.rect(), self.foto, self.foto.rect())


class Janela(QWidget):
    mudou = Signal(str)

    def __init__(self) -> None:
        super().__init__()
        self.setWindowTitle("EnergyFlow")
        self.setMinimumSize(1060, 680)
        self.estado: Estado | None = None
        self.aba = 0
        self.fechar_de_vez = False
        self._versao = -1
        self._carregado = 0.0
        self._veu = None
        self._fundo_chave = None
        self._raiz = QHBoxLayout(self)
        self._raiz.setContentsMargins(16, 16, 16, 16)
        self._raiz.setSpacing(16)
        self._pecas: list[QWidget] = []

    def montar(self, estado: Estado, demo: bool) -> None:
        """Cria (ou recria, ao trocar o tema) as telas."""
        self.estado, self.demo = estado, demo
        self._veu = None
        self._fundo_chave = None
        rolado = self.ajustes.posicao() if self._pecas else 0
        for peca in self._pecas:
            self._raiz.removeWidget(peca)
            peca.hide()
            peca.deleteLater()
        self.setStyleSheet(folha())

        lateral = Cartao()
        lateral.setFixedWidth(230)
        topo = QHBoxLayout()
        marca = QLabel()
        imagem = logo.imagem(round(44 * self.devicePixelRatioF()))
        imagem.setDevicePixelRatio(self.devicePixelRatioF())
        marca.setPixmap(imagem)
        topo.addWidget(marca)
        topo.addWidget(rotulo("EnergyFlow", "secao"), 1)
        lateral.corpo.addLayout(topo)
        self.botoes = QButtonGroup(self)
        for i, nome in enumerate(("Início", "Gráficos", "Eventos", "Ajustes")):
            b = QPushButton(nome)
            b.setObjectName("menu")
            b.setCheckable(True)
            b.setChecked(i == self.aba)
            b.clicked.connect(lambda _=False, i=i: self.ir(i))
            self.botoes.addButton(b, i)
            lateral.corpo.addWidget(b)
        lateral.corpo.addStretch(1)
        conexao = Cartao()
        self.ligacao = rotulo("", "secao", True)
        self.ligacao_detalhe = rotulo("", "fraco", True)
        conexao.corpo.addWidget(self.ligacao)
        conexao.corpo.addWidget(self.ligacao_detalhe)
        lateral.corpo.addWidget(conexao)

        self.paginas = QStackedWidget()
        self.inicio, self.graficos = Inicio(estado), Graficos(estado)
        self.eventos, self.ajustes = Eventos(estado), Ajustes(estado, demo)
        self.procurando = Procurando(estado.prefs.get("modelo", 0))
        for pagina in (self.inicio, self.graficos, self.eventos, self.ajustes, self.procurando):
            self.paginas.addWidget(pagina)
        self.ajustes.mudou.connect(self.mudou)
        self.procurando.escolha.connect(self.mudou)

        direita = QWidget()
        coluna = QVBoxLayout(direita)
        coluna.setContentsMargins(0, 0, 0, 0)
        self.titulo = rotulo("", "titulo")
        coluna.addWidget(self.titulo)
        coluna.addWidget(self.paginas, 1)
        self._pecas = [lateral, direita]
        self._raiz.addWidget(lateral)
        self._raiz.addWidget(direita, 1)
        self.ir(self.aba)
        if rolado:  # mudou uma opção: continua no mesmo lugar da tela
            QTimer.singleShot(0, self.ajustes, lambda a=self.ajustes: a.rolar(rolado))

    def ir(self, aba: int) -> None:
        mudou = aba != self.aba
        self.aba = aba
        self.botoes.button(aba).setChecked(True)
        self._carregado = 0.0
        self.atualizar()
        if mudou and self.isVisible():
            self._surgir()

    def _surgir(self) -> None:
        """A tela nova aparece sobre o fundo: um véu com o próprio fundo vai sumindo."""
        if self._veu is not None:
            self._veu.hide()
            self._veu.deleteLater()
        veu = self._veu = Veu(self.paginas)
        veu.setGeometry(self.paginas.rect())
        veu.foto = self.fundo().copy(self._recorte())
        veu.show()
        veu.raise_()

        def fim() -> None:
            if self._veu is veu:
                self._veu = None
                veu.hide()
                veu.deleteLater()
        anima.animar(veu, 1, 0, 220, veu.opacidade, fim)

    def _recorte(self) -> QRect:
        escala = self.devicePixelRatioF()
        canto = self.paginas.mapTo(self, QPoint(0, 0))
        return QRect(round(canto.x() * escala), round(canto.y() * escala),
                     round(self.paginas.width() * escala), round(self.paginas.height() * escala))

    def fundo(self) -> QPixmap:
        """O fundo com as luzes, desenhado uma vez e reaproveitado em todos os quadros."""
        escala = self.devicePixelRatioF()
        chave = (self.width(), self.height(), escala, tema.claro)
        if self._fundo_chave != chave:
            pix = QPixmap(round(self.width() * escala), round(self.height() * escala))
            pix.setDevicePixelRatio(escala)
            p = QPainter(pix)
            tema.aurora(p, self.width(), self.height())
            p.end()
            self._fundo, self._fundo_chave = pix, chave
        return self._fundo

    def atualizar(self) -> None:
        e = self.estado
        if e is None:
            return
        ip = e.prefs.get("ip", "")
        if self.demo:
            self.ligacao.setText("Dados de exemplo")
            self.ligacao_detalhe.setText("Demonstração ligada")
        elif e.conectado:
            self.ligacao.setText("Conectado")
            u = e.uptime
            self.ligacao_detalhe.setText(f"ESP32 em {ip}\nLigado há {u // 86400}d {u % 86400 // 3600}h")
        else:
            self.ligacao.setText("Sem conexão" if ip else "Procurando…")
            self.ligacao_detalhe.setText(f"Último endereço: {ip}" if ip else "Procurando o ESP32 na rede")
        # sem nenhuma leitura e sem histórico, a primeira tela é a de procurar
        procurando = (self.aba == 0 and not self.demo and not e.conectado and not e.banco.quantidade())
        pagina = 4 if procurando else self.aba
        self.paginas.setCurrentIndex(pagina)
        self.titulo.setText("" if procurando else ("Início", "Gráficos", "Eventos", "Ajustes")[self.aba])
        self.titulo.setVisible(not procurando)
        if not self.isVisible():
            return
        agora = time.monotonic()
        # com muito histórico a consulta pesa: gráficos e eventos renovam menos vezes
        carregar = self._versao != e.versao or agora - self._carregado >= (10 if pagina == 0 else 30)
        if carregar:
            self._versao, self._carregado = e.versao, agora
        if pagina == 0:
            self.inicio.atualizar(carregar)
        elif pagina == 1 and carregar:
            self.graficos.atualizar()
        elif pagina == 2 and carregar:
            self.eventos.atualizar()
        elif pagina == 4:
            self.procurando.medidor.mascote.definir(0, False, DORMINDO, 20, 0)

    def showEvent(self, ev) -> None:
        super().showEvent(ev)
        self._carregado = 0.0
        self.atualizar()

    def paintEvent(self, ev) -> None:
        QPainter(self).drawPixmap(0, 0, self.fundo())

    def closeEvent(self, ev) -> None:
        if not self.fechar_de_vez and self.estado and self.estado.prefs.get("bandeja", True):
            ev.ignore()
            self.hide()
        else:
            ev.accept()
            self.mudou.emit("sair")

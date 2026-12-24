"""O mascote solto: anda pela área de trabalho e pode ser arrastado para qualquer lugar."""

from __future__ import annotations

import time

from PySide6.QtCore import QPoint, QPointF, Qt, Signal
from PySide6.QtGui import QCursor, QGuiApplication, QPainter
from PySide6.QtWidgets import QMenu, QWidget

from .. import windows
from ..nucleo.passeio import SISTEMA, Area, Passeio, tela_cheia
from . import anima
from .mascote import DORMINDO, Mascote

MENOR, MAIOR = 28, 130  # raio do mascote solto, em pixels
TAMANHOS = (("Mini", 32), ("Pequeno", 45), ("Médio", 60), ("Grande", 90))


def telas() -> list[Area]:
    return [Area(g.x(), g.y(), g.width(), g.height())
            for g in (s.availableGeometry() for s in QGuiApplication.screens())]


class Pet(QWidget):
    abrir = Signal()
    mudou = Signal(str)  # opção trocada pelo menu ou pela roda do mouse

    def __init__(self, prefs: dict) -> None:
        super().__init__()
        self.prefs = prefs
        self.mascote = Mascote()
        self.mascote.solto = True
        self.passeio = Passeio(0, 0, 50, 50)
        self.ocupados: set = set()
        self._conhecidas: dict = {}
        self._antes = time.monotonic()
        self._olhou = 0.0
        self._pego: QPoint | None = None
        self._arrastou = False
        self._na_frente: bool | None = None
        self._flags = None
        self._menu: QMenu | None = None
        self._relogio = anima.relogio(self, self.tique)
        self._resto = QPointF()
        self._custo = 0.0
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.setToolTip("Arraste para onde quiser. Clique: efeito especial. Roda do mouse: tamanho. Botão direito: opções.")

    def aplicar(self) -> None:
        """Liga, desliga e ajusta conforme as opções."""
        if not self.prefs.get("pet"):
            self._relogio.stop()
            self.hide()
            return
        flags = (Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint
                 | Qt.WindowType.WindowDoesNotAcceptFocus | Qt.WindowType.NoDropShadowWindowHint)
        if self.prefs.get("pet_por_cima", True):
            flags |= Qt.WindowType.WindowStaysOnTopHint
        if flags != self._flags:
            self._flags = flags
            self.setWindowFlags(flags)
        ja_andava = self._relogio.isActive()
        raio = max(MENOR, min(MAIOR, self.prefs.get("pet_raio", 60)))
        lado = round(raio * 2.9) + 2
        self.setFixedSize(lado, lado)
        self.passeio.meia_l = self.passeio.meia_a = raio * 1.1
        self.passeio.parado = self.prefs.get("pet_parado", False)
        self.passeio.seguindo = self.prefs.get("pet_seguir", False)
        self.mascote.estilo = self.prefs.get("modelo", 0)
        areas = telas()
        if not ja_andava:  # ligando agora: volta para onde estava
            x, y = self.prefs.get("pet_x"), self.prefs.get("pet_y")
            if x is None or y is None:  # primeira vez: no canto de baixo da tela principal
                x, y = areas[0].x + areas[0].l - raio * 2, areas[0].y + areas[0].a - raio * 1.4
            self.passeio.mover(x, y)
        self.passeio.prender(areas)
        self._posicionar()
        self._na_frente = None
        self.show()
        self._antes, self._olhou = time.monotonic(), 0.0
        self._relogio.start(anima.quadro_ms())

    def _posicionar(self) -> None:
        # a janela só anda de pixel em pixel: o que sobra vai no desenho, sem tremer
        x, y = self.passeio.x - self.width() / 2, self.passeio.y - self.height() / 2
        self._resto = QPointF(x - int(x // 1), y - int(y // 1))
        self.move(int(x // 1), int(y // 1))

    def _guardar_lugar(self) -> None:
        self.prefs["pet_x"], self.prefs["pet_y"] = round(self.passeio.x), round(self.passeio.y)

    # ------------------------------------------------------------ andar

    def vigiar_tela_cheia(self) -> bool:
        """True se há jogo em tela cheia no monitor onde o mascote está."""
        hwnd, foco, d3d = windows.em_foco()
        for conhecida in list(self._conhecidas):
            janela = windows.olhar(conhecida)
            if janela and janela.cobre:
                self._conhecidas[conhecida] = janela
            else:
                del self._conhecidas[conhecida]
        if foco and foco.cobre and foco.classe not in SISTEMA:
            self._conhecidas[hwnd] = foco
        self.ocupados = tela_cheia(foco, d3d, self._conhecidas)
        return windows.monitor_de(int(self.winId())) in self.ocupados

    def tique(self) -> None:
        agora = time.monotonic()
        dt, self._antes = min(0.2, agora - self._antes), agora
        if agora - self._olhou >= 0.5:
            self._olhou = agora
            if self.vigiar_tela_cheia():
                self.hide()
                self._relogio.setInterval(500)
                return
            if not self.isVisible() or self.isMinimized():
                self.showNormal()
                self._na_frente = None
                self._relogio.setInterval(anima.quadro_ms())
            self._empilhar()
        if not self.isVisible():
            return
        menu_aberto = self._menu is not None and self._menu.isVisible()
        mouse = QCursor.pos()
        andou = self.passeio.passo(dt, telas(), self.mascote.humor != DORMINDO and not menu_aberto,
                                   (mouse.x(), mouse.y()))
        self.mascote.andando = self.passeio.direcao
        if andou:
            self._posicionar()
        # andando: um quadro por quadro do monitor; parado, 60 já basta e gasta bem menos
        ritmo = anima.intervalo(self._custo)
        intervalo = ritmo if andou else max(16, ritmo)
        if self._relogio.interval() != intervalo:
            self._relogio.setInterval(intervalo)
        self.update()

    def _empilhar(self) -> None:
        por_cima = self.prefs.get("pet_por_cima", True)
        # só na área de trabalho: atrás dos programas, mas na frente quando é ela que está em uso
        na_frente = por_cima or windows.area_de_trabalho_em_foco()
        if por_cima or na_frente != self._na_frente:
            windows.empilhar(int(self.winId()), na_frente)
        self._na_frente = na_frente

    def paintEvent(self, e) -> None:
        p = QPainter(self)
        p.translate(self._resto)
        inicio = time.monotonic()
        self.mascote.pintar(p, self.width() - 1, self.height() - 1, inicio)
        self._custo += ((time.monotonic() - inicio) * 1000 - self._custo) * .1

    # ------------------------------------------------------------ mouse

    def mousePressEvent(self, e) -> None:
        if e.button() == Qt.MouseButton.LeftButton:
            self._pego = e.globalPosition().toPoint() - QPoint(round(self.passeio.x), round(self.passeio.y))
            self._arrastou = False
            self.passeio.pegar()
            self.mascote.andando = 0
            self.setCursor(Qt.CursorShape.ClosedHandCursor)

    def mouseMoveEvent(self, e) -> None:
        if self._pego is None:
            return
        novo = e.globalPosition().toPoint() - self._pego
        if abs(novo.x() - self.passeio.x) + abs(novo.y() - self.passeio.y) > 3:
            self._arrastou = True
        self.passeio.mover(novo.x(), novo.y())
        self._posicionar()

    def mouseReleaseEvent(self, e) -> None:
        if self._pego is None or e.button() != Qt.MouseButton.LeftButton:
            return
        self._pego = None
        self.setCursor(Qt.CursorShape.OpenHandCursor)
        self.passeio.soltar(telas())
        if self._arrastou:
            self.mascote.pulo = 1.0  # um pulinho ao ser solto
        else:
            self.mascote.cutucar()  # clicado: mostra o efeito especial dele
        self._posicionar()
        self._guardar_lugar()

    def wheelEvent(self, e) -> None:
        passo = 4 if e.angleDelta().y() > 0 else -4
        raio = max(MENOR, min(MAIOR, self.prefs.get("pet_raio", 60) + passo))
        if e.angleDelta().y() and raio != self.prefs.get("pet_raio"):
            self._trocar("pet_raio", raio)

    def mouseDoubleClickEvent(self, e) -> None:
        if e.button() == Qt.MouseButton.LeftButton:
            self.abrir.emit()

    def menu(self) -> QMenu:
        m = QMenu(self)

        def opcao(onde, texto, chave, valor=None, marcado=None):
            a = onde.addAction(texto)
            a.setCheckable(True)
            a.setChecked(bool(self.prefs.get(chave)) if marcado is None else marcado)
            a.triggered.connect(lambda ligado: self._trocar(chave, ligado if valor is None else valor))
        opcao(m, "Ficar parado aqui", "pet_parado")
        opcao(m, "Seguir o mouse", "pet_seguir")
        opcao(m, "Ficar por cima dos programas", "pet_por_cima",
              marcado=self.prefs.get("pet_por_cima", True))
        tamanhos = m.addMenu("Tamanho")
        for nome, raio in TAMANHOS:
            opcao(tamanhos, nome, "pet_raio", raio, self.prefs.get("pet_raio", 60) == raio)
        m.addSeparator()
        m.addAction("Abrir o EnergyFlow").triggered.connect(self.abrir.emit)
        m.addAction("Esconder o mascote").triggered.connect(lambda: self._trocar("pet", False))
        return m

    def contextMenuEvent(self, e) -> None:
        self._menu = self.menu()
        self._menu.popup(e.globalPos())
        self._menu.activateWindow()  # assim ele fecha ao clicar fora

    def _trocar(self, chave: str, valor) -> None:
        self.prefs[chave] = valor
        if chave == "pet_parado" and valor:
            self.prefs["pet_seguir"] = False
        if chave == "pet_seguir" and valor:
            self.prefs["pet_parado"] = False
        self._guardar_lugar()
        self.aplicar()
        self.mudou.emit(chave)

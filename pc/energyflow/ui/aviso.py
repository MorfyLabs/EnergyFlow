"""Aviso próprio do EnergyFlow: entra deslizando no canto, por cima dos programas."""

from __future__ import annotations

from PySide6.QtCore import QPointF, QRectF, Qt, Signal
from PySide6.QtGui import QFontMetricsF, QGuiApplication, QPainter, QPen
from PySide6.QtWidgets import QApplication, QWidget

from .. import windows
from . import anima, tema
from .mascote import MascoteWidget

LARGURA, ALTURA, DURACAO = 380, 108, 8000


class Aviso(QWidget):
    abrir = Signal()
    fechou = Signal(object)

    def __init__(self, titulo: str, texto: str, modelo: int, porcento: int, humor: int,
                 limite: int, fluxo: int) -> None:
        super().__init__(None, Qt.WindowType.Tool | Qt.WindowType.FramelessWindowHint
                         | Qt.WindowType.WindowStaysOnTopHint | Qt.WindowType.WindowDoesNotAcceptFocus)
        self.titulo, self.texto = titulo, texto
        self.setAttribute(Qt.WidgetAttribute.WA_TranslucentBackground)
        self.setAttribute(Qt.WidgetAttribute.WA_ShowWithoutActivating)
        self.setFixedSize(LARGURA, ALTURA)
        self.setCursor(Qt.CursorShape.PointingHandCursor)
        self.mascote = MascoteWidget(modelo)
        self.mascote.setParent(self)
        self.mascote.mascote.solto = True  # sobra margem para o rabo e as faíscas
        self.mascote.setGeometry(6, 8, 92, 92)
        self.mascote.setAttribute(Qt.WidgetAttribute.WA_TransparentForMouseEvents)
        self.mascote.mascote.definir(porcento, True, humor, limite, fluxo)
        self.resta = 1.0
        self.saindo = False
        self._alvo_y = 0
        self._passado = 0
        self._relogio = anima.relogio(self, self._tique)
        self._animacao = None

    def lugar(self, posicao: int) -> None:
        """0 é o de baixo; os outros ficam empilhados em cima."""
        area = QGuiApplication.primaryScreen().availableGeometry()
        x, y = area.right() - LARGURA - 16, area.bottom() - (ALTURA + 10) * (posicao + 1) - 6
        self._alvo_y = y
        if not self.isVisible():
            self.move(area.right() + 1, y)
            self.setWindowOpacity(0)
            self.show()
            self._relogio.start(anima.quadro_ms())
            self._animacao = anima.animar(self, 0, 1, 380, lambda v: (self.setWindowOpacity(v), self.move(
                round(area.right() + 1 + (x - area.right() - 1) * v), self._alvo_y)))
        else:
            self._parar()
            self._animacao = anima.animar(self, self.y(), y, 250, lambda v: self.move(x, round(v)))

    def _parar(self) -> None:
        try:
            if self._animacao is not None:
                self._animacao.stop()
        except RuntimeError:  # já terminou e foi apagada
            pass
        self._animacao = None

    def encerrar(self) -> None:
        self.saindo = True
        self._relogio.stop()
        self._parar()
        self.hide()

    def _tique(self) -> None:
        if not self.underMouse():  # com o mouse em cima ele espera você ler
            self._passado += self._relogio.interval()
        self.resta = max(0.0, 1 - self._passado / DURACAO)
        self.update()
        if not self.resta:
            self.sair()

    def sair(self) -> None:
        if self.saindo:
            return
        self.saindo = True
        self._relogio.stop()
        x = self.x()
        self._parar()
        self._animacao = anima.animar(self, 0, 1, 260, lambda v: (self.setWindowOpacity(1 - v),
                                                 self.move(x + round(60 * v), self.y())),
                     lambda: self.fechou.emit(self))

    def mouseReleaseEvent(self, e) -> None:
        if e.position().x() < LARGURA - 40 or e.position().y() > 40:
            self.abrir.emit()
        self.sair()

    def paintEvent(self, e) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        caixa = QRectF(1, 1, LARGURA - 2, ALTURA - 2)
        p.setPen(QPen(tema.alfa(tema.AZUL, 110), 1.2))
        p.setBrush(tema.alfa(tema.FUNDO, 247))
        p.drawRoundedRect(caixa, 20, 20)
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(self.mascote.mascote.cor)
        p.drawRoundedRect(QRectF(20, ALTURA - 6, (LARGURA - 40) * self.resta, 3), 1.5, 1.5)
        for texto, fonte, cor, y in ((self.titulo, tema.fonte(16, 600), tema.BRANCO, 34),
                                     ("EnergyFlow", tema.fonte(11), tema.FRACO, ALTURA - 14)):
            p.setFont(fonte)
            p.setPen(cor)
            p.drawText(QPointF(100, y), QFontMetricsF(fonte).elidedText(
                texto, Qt.TextElideMode.ElideRight, LARGURA - 140))
        p.setFont(tema.fonte(13))
        p.setPen(tema.SUAVE)
        p.drawText(QRectF(100, 42, LARGURA - 116, 46), Qt.TextFlag.TextWordWrap, self.texto)
        p.setPen(QPen(tema.FRACO, 1.6))
        for a, b in ((0, 1), (1, 0)):
            p.drawLine(QPointF(LARGURA - 26, 18 + 9 * a), QPointF(LARGURA - 17, 18 + 9 * b))


class Avisos:
    """A pilha de avisos no canto da tela."""

    def __init__(self, ao_clicar) -> None:
        self.abertos: list[Aviso] = []
        self.ao_clicar = ao_clicar
        # um aviso fecha de dentro da própria animação: só é apagado depois, por outro
        self._guardados: list[Aviso] = []

    def mostrar(self, *dados) -> None:
        novo = Aviso(*dados)
        novo.abrir.connect(self.ao_clicar)
        novo.fechou.connect(self._fechou)
        self.abertos.insert(0, novo)
        for velho in self.abertos[3:]:
            velho.sair()
        self._arrumar()
        QApplication.beep()

    def _fechou(self, aviso: Aviso) -> None:
        if aviso in self.abertos:
            self.abertos.remove(aviso)
        aviso.encerrar()
        self._guardados = [aviso, *self._guardados][:4]
        self._arrumar()

    def _arrumar(self) -> None:
        for i, aviso in enumerate(self.abertos):
            if not aviso.saindo:
                aviso.lugar(i)

    def fechar_tudo(self) -> None:
        for aviso in self.abertos:
            aviso.encerrar()
        self._guardados = [*self.abertos, *self._guardados]
        self.abertos.clear()


def tela_cheia_exclusiva() -> bool:
    """Jogo em Direct3D exclusivo: nenhuma janela nossa aparece por cima."""
    return windows.em_foco()[2]

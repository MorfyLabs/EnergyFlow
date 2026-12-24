"""O logo do app (a pilha com rostinho), o mesmo desenho do ícone do celular."""

from __future__ import annotations

from PySide6.QtCore import QRectF, Qt
from PySide6.QtGui import QColor, QIcon, QPainter, QPainterPath, QPen, QPixmap

_FUNDO, _VERDE = QColor("#111736"), QColor("#35E0A1")


def desenhar(p: QPainter, lado: float) -> None:
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    p.scale(lado / 108, lado / 108)
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(_FUNDO)
    p.drawRoundedRect(QRectF(0, 0, 108, 108), 28, 28)
    p.translate(54, 54)
    p.scale(1.22, 1.22)  # no quadrado, a pilha ocupa mais do que no ícone redondo
    p.translate(-54, -54)
    p.setBrush(_VERDE)
    p.drawRoundedRect(QRectF(43, 24, 22, 12), 3, 3)
    p.drawRoundedRect(QRectF(32, 30, 44, 52), 11, 11)
    p.setBrush(_FUNDO)
    for x in (44, 64):
        p.drawEllipse(QRectF(x - 4, 49, 8, 8))
    boca = QPainterPath()
    boca.moveTo(47, 64)
    boca.quadTo(54, 71, 61, 64)
    p.strokePath(boca, QPen(_FUNDO, 3.5, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap))
    p.setBrush(QColor(255, 143, 168, 0x88))
    for x in (39, 69):
        p.drawEllipse(QRectF(x - 4, 60, 8, 6))
    p.restore()


def imagem(lado: int) -> QPixmap:
    pix = QPixmap(lado, lado)
    pix.fill(Qt.GlobalColor.transparent)
    p = QPainter(pix)
    desenhar(p, lado)
    p.end()
    return pix


def icone() -> QIcon:
    i = QIcon()
    for lado in (16, 24, 32, 48, 64, 128, 256):
        i.addPixmap(imagem(lado))
    return i

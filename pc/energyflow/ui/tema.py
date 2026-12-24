"""Cores, fontes e o fundo, iguais aos do app do celular (Ui.java e AuroraView.java)."""

from __future__ import annotations

import sys
from pathlib import Path

from PySide6.QtCore import QPointF, Qt
from PySide6.QtGui import QColor, QFont, QFontDatabase, QPainter, QRadialGradient

claro = False
FUNDO = BRANCO = SUAVE = FRACO = CARTAO = BORDA = VERDE = AZUL = AMARELO = VERMELHO = LILAS = ROSA = TINTA = QColor()


def _c(argb: int) -> QColor:
    return QColor((argb >> 16) & 255, (argb >> 8) & 255, argb & 255, (argb >> 24) & 255)


def usar(e_claro: bool) -> None:
    global claro, FUNDO, BRANCO, SUAVE, FRACO, CARTAO, BORDA, VERDE, AZUL, AMARELO, VERMELHO, LILAS, ROSA, TINTA
    claro = e_claro
    c = e_claro
    FUNDO = _c(0xFFF4F5FD if c else 0xFF0B0F22)
    BRANCO = _c(0xFF1C2244 if c else 0xFFF4F6FF)  # texto principal
    SUAVE = _c(0xFF59628B if c else 0xFF9AA3C7)
    FRACO = _c(0xFF7C84AA if c else 0xFF6A7399)
    CARTAO = _c(0xE6FFFFFF if c else 0xB3171E3D)
    BORDA = _c(0x172A3577 if c else 0x1FFFFFFF)
    VERDE = _c(0xFF10B57E if c else 0xFF35E0A1)
    AZUL = _c(0xFF1E9BEA if c else 0xFF52C7FF)
    AMARELO = _c(0xFFE9940F if c else 0xFFFFC566)
    VERMELHO = _c(0xFFE94A6F if c else 0xFFFF6F8B)
    LILAS = _c(0xFF7E68F2 if c else 0xFFA594FF)
    ROSA = _c(0xFFEA6CB2 if c else 0xFFFF9BD2)
    TINTA = _c(0xFF263066 if c else 0xFFFFFFFF)


usar(False)


def alfa(cor: QColor, a: int) -> QColor:
    nova = QColor(cor)
    nova.setAlpha(max(0, min(255, int(a))))
    return nova


def css(cor: QColor) -> str:
    return f"rgba({cor.red()},{cor.green()},{cor.blue()},{cor.alpha()})"


FAMILIA = "Outfit"


def pasta_fontes() -> Path:
    if getattr(sys, "frozen", False):
        return Path(sys._MEIPASS) / "fontes"
    return Path(__file__).resolve().parents[3] / "app" / "assets" / "fontes"


def carregar_fontes() -> None:
    global FAMILIA
    for arquivo in sorted(pasta_fontes().glob("*.ttf")):
        numero = QFontDatabase.addApplicationFont(str(arquivo))
        familias = QFontDatabase.applicationFontFamilies(numero)
        if familias:
            FAMILIA = familias[0]


def fonte(pixels: float, peso: int = QFont.Weight.Normal) -> QFont:
    f = QFont(FAMILIA)
    f.setPixelSize(max(1, round(pixels)))
    f.setWeight(QFont.Weight(peso))
    return f


def aurora(p: QPainter, largura: int, altura: int) -> None:
    """Três luzes suaves e algumas estrelinhas."""
    p.fillRect(0, 0, largura, altura, FUNDO)
    raio = max(largura, altura) * 0.45
    p.setPen(Qt.PenStyle.NoPen)
    for cor, x, y in ((VERDE, 0.05, 0.08), (LILAS, 1.0, 0.34), (AZUL, 0.2, 0.92)):
        g = QRadialGradient(QPointF(largura * x, altura * y), raio)
        g.setColorAt(0, alfa(cor, 0x2E if claro else 0x3D))
        g.setColorAt(1, alfa(cor, 0))
        p.fillRect(0, 0, largura, altura, g)
    p.setRenderHint(QPainter.RenderHint.Antialiasing)
    for i in range(18):
        p.setBrush(QColor(255, 255, 255, 35 + i * 3))
        r = 1.6 if i % 3 == 0 else 1.0
        p.drawEllipse(QPointF(largura * ((i * 0.618 + 0.11) % 1), altura * ((i * 0.377 + 0.05) % 1)), r, r)

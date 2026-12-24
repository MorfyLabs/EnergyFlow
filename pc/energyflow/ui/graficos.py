"""Gráfico de tensão ou carga, com as quedas marcadas. Roda zoom, arrasta e mostra o valor."""

from __future__ import annotations

import time

from PySide6.QtCore import QPointF, QRectF, Qt, Signal
from PySide6.QtGui import QFontMetricsF, QLinearGradient, QPainter, QPainterPath, QPen
from PySide6.QtWidgets import QWidget

from ..nucleo import eixo, eventos
from ..nucleo.banco import Banco
from ..nucleo.detector import porcentagem
from . import anima, tema
from .tema import alfa


def fuso() -> int:
    return time.localtime().tm_gmtoff


class Grafico(QWidget):
    navegou = Signal()

    def __init__(self, periodo: int, carga: bool = False, navegavel: bool = False) -> None:
        super().__init__()
        self.periodo, self.carga, self.navegavel = periodo, carga, navegavel
        self.inicio, self.duracao = 0, periodo or 3600
        self.fixo = False  # o usuário moveu: não acompanha mais o agora
        self.pontos: list = []
        self.faixas: list = []
        self._primeiro = -1
        self._grupo = 60
        self._revelado = 1.0
        self._mouse: float | None = None
        self._arrasto: tuple[float, int] | None = None
        self.setMinimumHeight(110)
        self.setMouseTracking(True)

    def periodo_novo(self, periodo: int) -> None:
        self.periodo, self.fixo = periodo, False
        self.revelar()

    def revelar(self) -> None:
        anima.animar(self, 0, 1, 450, self._revelar)

    def _revelar(self, v: float) -> None:
        self._revelado = v
        self.update()

    def carregar(self, banco: Banco, na_bateria: bool) -> None:
        agora = int(time.time())
        self._primeiro = banco.primeiro()
        if not self.fixo:
            if self.periodo:
                de = banco.primeiro(agora - self.periodo)
                self.duracao = eixo.ajustar(self.periodo, de, agora)
            else:  # tudo
                self.duracao = max(eixo.MENOR_JANELA, agora - self._primeiro) if self._primeiro >= 0 else 3600
            self.inicio = agora - self.duracao
        fim = self.inicio + self.duracao
        self._grupo = eixo.grupo(self.duracao, 360)
        folga = self.duracao if self.navegavel else self._grupo
        self.pontos = banco.agrupado(self.inicio - folga, fim + 1 + folga, self._grupo, fuso())
        self.faixas = eventos.na_bateria(banco.eventos_desde(self.inicio - 7 * eixo.DIA), agora, na_bateria)
        self.update()

    def visiveis(self) -> list:
        fim = self.inicio + self.duracao
        return [x for x in self.pontos if self.inicio - self._grupo <= x.t <= fim]

    def _valor(self, mv: int) -> float:
        return porcentagem(mv / 1000) if self.carga else mv / 1000

    def _texto(self, v: float) -> str:
        return f"{v:.0f}%" if self.carga else f"{v:.2f}".replace(".", ",") + " V"

    def _area(self) -> QRectF:
        return QRectF(52, 8, self.width() - 62, self.height() - 30)

    def paintEvent(self, e) -> None:
        p = QPainter(self)
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        p.setFont(tema.fonte(12))
        a = self._area()
        if not self.pontos:
            p.setPen(tema.FRACO)
            p.drawText(self.rect(), Qt.AlignmentFlag.AlignCenter, "Ainda sem histórico neste período")
            return
        if self.carga:
            menor, maior = 0.0, 100.0
        else:
            visiveis = self.visiveis() or self.pontos
            menor = min(x.min for x in visiveis) / 1000 - 0.05
            maior = max(x.max for x in visiveis) / 1000 + 0.05
        faixa = max(0.01, maior - menor)

        def px(t: float) -> float:
            return a.left() + a.width() * eixo.fracao(t, 0, self.inicio, self.duracao)

        def py(v: float) -> float:
            return a.bottom() - a.height() * (v - menor) / faixa

        p.save()
        p.setClipRect(a)
        for ini, fim in self.faixas:
            p.fillRect(QRectF(px(ini), a.top(), max(2.0, px(fim) - px(ini)), a.height()), alfa(tema.AMARELO, 34))
        p.restore()

        metrica = QFontMetricsF(p.font())
        passo = 25 if self.carga else eixo.passo_valor(faixa, max(2, int(a.height() // 38)))
        v = -(-menor // passo) * passo
        while v <= maior + 1e-9:
            y = py(v)
            p.setPen(QPen(alfa(tema.TINTA, 20), 1))
            p.drawLine(QPointF(a.left(), y), QPointF(a.right(), y))
            p.setPen(tema.FRACO)
            t = self._texto(v)
            p.drawText(QPointF(a.left() - 6 - metrica.horizontalAdvance(t), y + 4), t)
            v += passo
        marca_passo = eixo.passo_tempo(self.duracao, max(2, int(a.width() // 90)))
        marca = eixo.primeira_marca(self.inicio, marca_passo, fuso())
        formato = "%d/%m" if marca_passo >= eixo.DIA else "%H:%M"
        while marca <= self.inicio + self.duracao:
            t = time.strftime(formato, time.localtime(marca))
            largura = metrica.horizontalAdvance(t)
            x = min(max(px(marca) - largura / 2, a.left()), a.right() - largura)
            p.drawText(QPointF(x, a.bottom() + 17), t)
            marca += marca_passo

        p.save()
        p.setClipRect(a.adjusted(-2, -4, (a.width() + 4) * self._revelado - a.width() - 2, 4))
        trechos: list[list] = [[]]
        anterior = None
        for ponto in self.pontos:
            t = eixo.momento(ponto.t, self._grupo, self._primeiro, int(time.time()))
            if anterior is not None and ponto.t - anterior > eixo.lacuna(self._grupo):
                trechos.append([])
            anterior = ponto.t
            trechos[-1].append((px(t), ponto))
        for trecho in filter(None, trechos):
            linha = QPainterPath(QPointF(trecho[0][0], py(self._valor(trecho[0][1].med))))
            for x, ponto in trecho[1:]:
                linha.lineTo(x, py(self._valor(ponto.med)))
            if len(trecho) == 1:
                linha.lineTo(trecho[0][0] + 1, linha.currentPosition().y())
            area = QPainterPath(linha)
            area.lineTo(linha.currentPosition().x(), a.bottom())
            area.lineTo(trecho[0][0], a.bottom())
            g = QLinearGradient(0, a.top(), 0, a.bottom())
            g.setColorAt(0, alfa(tema.AZUL, 80))
            g.setColorAt(1, alfa(tema.AZUL, 0))
            p.fillPath(area, g)
            cor = QLinearGradient(a.left(), 0, a.right(), 0)
            cor.setColorAt(0, tema.VERDE)
            cor.setColorAt(1, tema.AZUL)
            p.strokePath(linha, QPen(cor, 2.4, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap,
                                     Qt.PenJoinStyle.RoundJoin))
        p.restore()
        if self._mouse is not None and a.left() <= self._mouse <= a.right():
            self._marcador(p, a, px, py, metrica)

    def _marcador(self, p, a, px, py, metrica) -> None:
        ponto = min(self.pontos, key=lambda q: abs(px(q.t + self._grupo // 2) - self._mouse))
        x = min(max(px(ponto.t + self._grupo // 2), a.left()), a.right())
        y = py(self._valor(ponto.med))
        p.setPen(QPen(alfa(tema.TINTA, 70), 1, Qt.PenStyle.DashLine))
        p.drawLine(QPointF(x, a.top()), QPointF(x, a.bottom()))
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(tema.BRANCO)
        p.drawEllipse(QPointF(x, y), 4, 4)
        texto = (f"{time.strftime('%d/%m %H:%M', time.localtime(ponto.t))}  •  "
                 f"{ponto.med / 1000:.2f} V  •  {porcentagem(ponto.med / 1000)}%")
        largura = metrica.horizontalAdvance(texto) + 20
        r = QRectF(min(max(x - largura / 2, a.left()), a.right() - largura), a.top(), largura, 24)
        p.setBrush(tema.FUNDO)
        p.setPen(QPen(tema.BORDA, 1))
        p.drawRoundedRect(r, 8, 8)
        p.setPen(tema.BRANCO)
        p.drawText(r, Qt.AlignmentFlag.AlignCenter, texto)

    # ------------------------------------------------------------ navegação

    def _mover(self, inicio: int, duracao: int) -> None:
        self.inicio, self.duracao = eixo.limitar(inicio, duracao, self._primeiro, int(time.time()))
        self.fixo = True
        self.update()
        self.navegou.emit()

    def wheelEvent(self, e) -> None:
        if not self.navegavel or not e.angleDelta().y():
            return e.ignore()
        a = self._area()
        f = min(1.0, max(0.0, (e.position().x() - a.left()) / max(1.0, a.width())))
        nova = int(self.duracao * (0.8 if e.angleDelta().y() > 0 else 1.25))
        self._mover(int(self.inicio + f * (self.duracao - nova)), nova)

    def mousePressEvent(self, e) -> None:
        if self.navegavel and e.button() == Qt.MouseButton.LeftButton:
            self._arrasto = (e.position().x(), self.inicio)

    def showEvent(self, e) -> None:
        self.revelar()

    def mouseReleaseEvent(self, e) -> None:
        self._arrasto = None

    def mouseMoveEvent(self, e) -> None:
        self._mouse = e.position().x()
        if self._arrasto:
            x0, inicio = self._arrasto
            self._mover(int(inicio - (self._mouse - x0) / max(1.0, self._area().width()) * self.duracao),
                        self.duracao)
        self.update()

    def leaveEvent(self, e) -> None:
        self._mouse = None
        self.update()

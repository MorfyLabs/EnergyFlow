"""O mascote da bateria, desenhado como no celular (MedidorView.java): onze modelos com
líquido, rostinho, anel de carga, o jeito de se mexer de cada um e os efeitos de energia."""

from __future__ import annotations

import math
import random
import time
from bisect import bisect_left
from math import cos, sin

from PySide6.QtCore import QPointF, QRectF, Qt
from PySide6.QtGui import (QColor, QFont, QFontMetricsF, QLinearGradient, QPainter, QPainterPath,
                           QPen, QRadialGradient, QTransform)
from PySide6.QtWidgets import QWidget

from . import anima, tema
from .tema import alfa

DORMINDO, FELIZ, CARREGANDO, ATENTO, PREOCUPADO = range(5)
BOLHA, QUADRADINHO, PILHA, GATINHO, CORACAO, NUVEM, FANTASMA, CAFE, ROBO, PLANETA, LAMPADA = range(11)
MODELOS = ["Bolha", "Quadradinho", "Pilha", "Gatinho", "Coração", "Nuvem", "Fantasminha",
           "Cafezinho", "Robozinho", "Planeta", "Lâmpada"]

# por modelo: tamanho do corpo, altura do número, altura do rosto, letra e rosto
_ESCALA = (.93, .93, .93, .88, .85, .85, .86, .76, .82, .86, .81)
_NUMERO = (-.08, -.08, -.06, -.04, -.12, -.02, -.18, .07, -.02, -.06, -.16)
_ROSTO = (.34, .34, .40, .40, .22, .34, .26, .50, .40, .24, .24)
_LETRA = (.54, .54, .46, .52, .46, .50, .50, .50, .50, .42, .44)
_CARA = (1, 1, .9, 1, 1, 1, 1, 1, 1, .78, .85)
ESPECIAL = 2.4  # segundos do efeito especial de cada bichinho
# o que cada um faz (mostrado na escolha do mascote)
ESPECIAIS = ("solta bolhas que estouram", "dá um salto mortal com confete", "solta raios elétricos",
             "pesca peixinhos e mia", "explode em corações", "abre um arco-íris", "some e faz buu!",
             "faz um coração de vapor", "escaneia e conta em binário", "lança um foguete",
             "tem uma ideia brilhante")


def _a(cor: QColor, v: float) -> QColor:
    return alfa(cor, round(255 * max(0.0, min(1.0, v))))


def _branco(v: float) -> QColor:
    return _a(QColor(255, 255, 255), v)


def _retangulo(x0: float, y0: float, x1: float, y1: float) -> QRectF:
    return QRectF(x0, y0, x1 - x0, y1 - y0)


def _riscar(p: QPainter, cor: QColor, largura: float, caminho: QPainterPath) -> None:
    p.strokePath(caminho, QPen(cor, largura, Qt.PenStyle.SolidLine, Qt.PenCapStyle.RoundCap,
                               Qt.PenJoinStyle.RoundJoin))


def _linha(p: QPainter, cor: QColor, largura: float, x0, y0, x1, y1) -> None:
    c = QPainterPath(QPointF(x0, y0))
    c.lineTo(x1, y1)
    _riscar(p, cor, largura, c)


def _arco(p: QPainter, cor: QColor, largura: float, r: QRectF, inicio: float, giro: float) -> None:
    c = QPainterPath()
    c.arcMoveTo(r, -inicio)  # o Android conta os graus no sentido do relógio; o Qt, ao contrário
    c.arcTo(r, -inicio, -giro)
    _riscar(p, cor, largura, c)


def _circulo(p: QPainter, cor: QColor, x: float, y: float, raio: float) -> None:
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(cor)
    p.drawEllipse(QPointF(x, y), raio, raio)


def _oval(p: QPainter, cor: QColor, r: QRectF) -> None:
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(cor)
    p.drawEllipse(r)


def _redondo(p: QPainter, cor: QColor, r: QRectF, raio: float) -> None:
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(cor)
    p.drawRoundedRect(r, raio, raio)


def _brilhinho(p, x, y, tam, cor) -> None:
    c = QPainterPath(QPointF(x, y - tam))
    for px, py in ((x + tam, y), (x, y + tam), (x - tam, y), (x, y - tam)):
        c.quadTo(x, y, px, py)
    p.fillPath(c, cor)


def _raio(p, x, y, tam, cor) -> None:
    c = QPainterPath()
    for i, (a, b) in enumerate(((.15, -1), (-.55, .15), (-.05, .15), (-.2, 1), (.55, -.2), (.05, -.2))):
        (c.lineTo if i else c.moveTo)(x + tam * a, y + tam * b)
    c.closeSubpath()
    p.fillPath(c, cor)


def _coracao(p, x, y, tam, cor) -> None:
    c = QPainterPath(QPointF(x, y + tam))
    c.cubicTo(x - tam * 1.6, y - tam * .1, x - tam * .7, y - tam * 1.3, x, y - tam * .45)
    c.cubicTo(x + tam * .7, y - tam * 1.3, x + tam * 1.6, y - tam * .1, x, y + tam)
    p.fillPath(c, cor)


def _unir(a: QPainterPath, b: QPainterPath) -> QPainterPath:
    """União feita ampliada: no tamanho 1 o Qt transforma as curvas em poucos lados."""
    t = QTransform.fromScale(200, 200)
    return t.inverted()[0].map(t.map(a).united(t.map(b)))


class _Anel:
    """O contorno em volta do corpo, do alto ao centro e no sentido do relógio."""

    def __init__(self, pontos: list[QPointF]) -> None:
        self.pontos = pontos + pontos[:1]
        self.soma = [0.0]
        for a, b in zip(self.pontos, self.pontos[1:]):
            self.soma.append(self.soma[-1] + math.hypot(b.x() - a.x(), b.y() - a.y()))
        self.total = self.soma[-1]

    def ponto(self, d: float) -> QPointF:
        i = min(len(self.pontos) - 1, max(1, bisect_left(self.soma, d)))
        a, b = self.pontos[i - 1], self.pontos[i]
        f = (d - self.soma[i - 1]) / ((self.soma[i] - self.soma[i - 1]) or 1)
        return QPointF(a.x() + (b.x() - a.x()) * f, a.y() + (b.y() - a.y()) * f)

    def trecho(self, de: float, ate: float) -> QPainterPath:
        de, ate = max(0.0, de), min(self.total, ate)
        c = QPainterPath(self.ponto(de))
        for i in range(bisect_left(self.soma, de), bisect_left(self.soma, ate)):
            c.lineTo(self.pontos[i])
        c.lineTo(self.ponto(ate))
        return c


class Mascote:
    """O desenho e o estado dele; serve à tela inicial, às miniaturas e ao mascote solto."""

    def __init__(self, modelo: int = 0, parado: bool = False) -> None:
        self.estilo = modelo
        self.parado = parado  # miniatura: não se mexe
        self.solto = False  # na área de trabalho: sem o halo, que bloquearia cliques
        self.alvo = self.nivel = self.agitacao = self.pulo = 0.0
        self.valido = False
        self.humor, self.fluxo = DORMINDO, 0
        self.cor, self.cor2 = tema.VERDE, tema.AZUL
        self.andando = 0  # -1 esquerda, 1 direita
        self._inclina = 0.0
        self._antes: float | None = None
        self._cache = None
        self.especial: float | None = None  # 0 a 1 enquanto o efeito especial acontece
        self._espera = random.uniform(5, 10)

    def cutucar(self) -> None:
        """Faz o efeito especial agora."""
        if self.humor != DORMINDO and self.especial is None:
            self.especial, self.pulo = 0.0, 0.6

    def _avancar(self, dt: float) -> None:
        if self.especial is not None:
            self.especial += dt / ESPECIAL
            if self.especial >= 1:
                self.especial, self._espera = None, random.uniform(9, 16)
        elif self.humor != DORMINDO:
            self._espera -= dt
            if self._espera <= 0:
                self.especial = 0.0

    def modelo(self, qual: int) -> None:
        self.estilo = max(0, min(len(MODELOS) - 1, qual))
        self.pulo = 1.0

    def definir(self, porcento: int, conectado: bool, humor: int, limite: int, fluxo: int) -> None:
        novo = porcento if conectado else 0
        if abs(novo - self.alvo) >= 1:
            self.agitacao = min(1.0, self.agitacao + abs(novo - self.alvo) / 25)
        h = humor if conectado else DORMINDO
        if h != self.humor:
            self.pulo = 1.0
        self.valido, self.alvo, self.humor = conectado, novo, h
        self.fluxo = fluxo if conectado else 0
        if conectado and porcento <= limite:
            self.cor, self.cor2 = tema.VERMELHO, tema.ROSA
        elif self.fluxo > 0:
            self.cor, self.cor2 = tema.AZUL, tema.LILAS
        elif self.fluxo < 0:
            self.cor, self.cor2 = tema.AMARELO, QColor(0xFF, 0x94, 0x66)
        else:
            self.cor, self.cor2 = tema.VERDE, tema.AZUL

    # ------------------------------------------------------------ formas

    def _forma(self, t: float) -> QPainterPath:
        """Contorno de cada modelo, em coordenadas de -1 a 1."""
        e = self.estilo
        f = QPainterPath()
        if e == QUADRADINHO:
            f.addRoundedRect(_retangulo(-.94, -.94, .94, .94), .46, .46)
        elif e == PILHA:
            f.addRoundedRect(_retangulo(-.70, -.87, .70, 1.02), .30, .30)
            parte = QPainterPath()
            parte.addRoundedRect(_retangulo(-.30, -1.05, .30, -.76), .09, .09)
            f = _unir(f, parte)
        elif e == GATINHO:
            f.addEllipse(QPointF(0, .08), .92, .92)
            for lado in (-1, 1):
                o = QPainterPath(QPointF(lado * .88, -.20))
                o.lineTo(lado * .83, -.90)
                o.quadTo(lado * .80, -1.10, lado * .62, -1.0)
                o.lineTo(lado * .18, -.70)
                o.closeSubpath()
                f = _unir(f, o)
        elif e == CORACAO:
            f.moveTo(0, -.55)
            f.cubicTo(.22, -1.08, 1.10, -1.02, 1.10, -.30)
            f.cubicTo(1.10, .30, .52, .66, 0, 1.02)
            f.cubicTo(-.52, .66, -1.10, .30, -1.10, -.30)
            f.cubicTo(-1.10, -1.02, -.22, -1.08, 0, -.55)
            f.closeSubpath()
        elif e == NUVEM:
            f.addRoundedRect(_retangulo(-.62, -.05, .62, .76), .2, .2)
            for x, y, r in ((-.60, .24, .52), (.62, .26, .50), (-.20, -.20, .66), (.38, -.08, .54)):
                bola = QPainterPath()
                bola.addEllipse(QPointF(x, y), r, r)
                f = _unir(f, bola)
        elif e == FANTASMA:
            f.moveTo(-.88, .92)
            f.lineTo(-.88, -.10)
            f.cubicTo(-.88, -.66, -.50, -1.04, 0, -1.04)
            f.cubicTo(.50, -1.04, .88, -.66, .88, -.10)
            f.lineTo(.88, .92)
            for i in range(1, 25):  # a barra ondula
                x = .88 - 1.76 * i / 24
                borda = sin(i / 24 * math.pi)
                f.lineTo(x, .92 + .13 * abs(sin(i * math.pi / 8)) + .045 * borda * sin(t * 4 + i * .7))
            f.closeSubpath()
        elif e == CAFE:
            f.moveTo(-.86, -.52)
            f.quadTo(-.86, -.60, -.76, -.60)
            f.lineTo(.56, -.60)
            f.quadTo(.66, -.60, .66, -.52)
            f.lineTo(.66, .36)
            f.cubicTo(.66, .72, .40, .92, .08, .92)
            f.lineTo(-.28, .92)
            f.cubicTo(-.60, .92, -.86, .72, -.86, .36)
            f.closeSubpath()
        elif e == ROBO:
            f.addRoundedRect(_retangulo(-.86, -.68, .86, .96), .30, .30)
        elif e == PLANETA:
            f.addEllipse(QPointF(0, 0), .80, .80)
        elif e == LAMPADA:
            f.moveTo(0, -.98)
            f.cubicTo(.52, -.98, .90, -.62, .90, -.14)
            f.cubicTo(.90, .24, .56, .40, .46, .72)
            f.quadTo(.44, .84, .32, .84)
            f.lineTo(-.32, .84)
            f.quadTo(-.44, .84, -.46, .72)
            f.cubicTo(-.56, .40, -.90, .24, -.90, -.14)
            f.cubicTo(-.90, -.62, -.52, -.98, 0, -.98)
            f.closeSubpath()
        else:
            f.addEllipse(QPointF(0, 0), 1, 1)
        f.setFillRule(Qt.FillRule.WindingFill)
        return f

    def _anel(self, forma: QPainterPath, folga: float, s: float, cx: float, cy: float) -> _Anel:
        n = 96 if self.estilo == FANTASMA else 160
        unidade = [forma.pointAtPercent(i / n) for i in range(n)]
        inicio = min(range(n), key=lambda i: abs(unidade[i].x()) * 40 + unidade[i].y())
        passo = 1 if unidade[(inicio + 3) % n].x() >= unidade[inicio].x() else -1
        caixa = forma.boundingRect()
        ex, ey = 1 + 2 * (folga / s) / caixa.width(), 1 + 2 * (folga / s) / caixa.height()
        c = caixa.center()
        return _Anel([QPointF(cx + s * (c.x() + (unidade[(inicio + passo * k) % n].x() - c.x()) * ex),
                              cy + s * (c.y() + (unidade[(inicio + passo * k) % n].y() - c.y()) * ey))
                      for k in range(n)])

    # ------------------------------------------------------------ desenho

    def pintar(self, p: QPainter, largura: float, altura: float, agora: float) -> None:
        dt = .016 if self._antes is None else max(0.0, min(.1, agora - self._antes))
        self._antes = agora
        t = 1.0 if self.parado else agora % 3600
        self.nivel += (self.alvo - self.nivel) * (1 - math.exp(-dt * 2.6))
        self._inclina += (self.andando - self._inclina) * (1 - math.exp(-dt * 4))
        if self.parado or abs(self.alvo - self.nivel) < 0.3:
            self.nivel = self.alvo
        self.agitacao *= math.exp(-dt * 1.4)
        self.pulo *= math.exp(-dt * 3.2)
        if self.parado:
            self.agitacao = self.pulo = 0
            self.especial = None
        else:
            self._avancar(dt)

        cx, cy = largura / 2, altura / 2
        # solto na área de trabalho sobra margem para rabo, antena e faíscas
        raio = min(min(largura, altura) / 2 / (1.45 if self.solto else 1) - 3, 150)
        if raio <= 8:
            return
        esp = min(9, raio * .065)
        s = (raio - esp * 1.9) * _ESCALA[self.estilo]
        grande = not self.parado and raio > (45 if self.solto else 70)
        self._tam = (largura, altura)

        p.save()
        p.setRenderHint(QPainter.RenderHint.Antialiasing)
        if not self.parado and not self.solto:
            self._halo(p, t, cx, cy, s)
        if grande and self.valido:
            self._energia(p, False, t, cx, cy, s)
        p.save()
        if not self.parado:
            self._mexer(p, t, cx, cy, s)
        v = self.especial
        if v is not None:
            if self.estilo == FANTASMA:  # some e reaparece
                p.setOpacity(p.opacity() * (1 - .85 * math.sin(min(1, v / .6) * math.pi)))
            self._especial(p, False, v, cx, cy, s, None)
        self._enfeite(p, False, t, cx, cy, s, None)

        chave = (self.estilo, s, cx, cy)
        if self._cache is None or self._cache[0] != chave or (self.estilo == FANTASMA and not self.parado):
            forma = self._forma(t)
            corpo = QTransform().translate(cx, cy).scale(s, s).map(forma)
            corpo.setFillRule(Qt.FillRule.WindingFill)
            self._cache = (chave, corpo, self._anel(forma, esp * 1.55, s, cx, cy))
        _, corpo, anel = self._cache

        self._desenhar_arco(p, t, anel, esp)
        p.fillPath(corpo, QColor(255, 255, 255) if tema.claro else
                   QColor(0x15, 0x1B, 0x38, 255 if self.estilo == PLANETA or self.solto else 0xCC))
        self._liquido(p, t, corpo, cx, cy, s)
        self._conteudo(p, t, cx, cy, s)
        self._enfeite(p, True, t, cx, cy, s, corpo.boundingRect())
        if v is not None:
            self._especial(p, True, v, cx, cy, s, corpo)
        p.restore()
        if grande:
            self._energia(p, True, t, cx, cy, s)
        p.restore()

    def _mexer(self, p: QPainter, t: float, cx: float, cy: float, s: float) -> None:
        """O jeito de se mexer de cada modelo."""
        sx = sy = 1.0
        dx = dy = giro = 0.0
        pe = cy + s
        e, humor, fluxo = self.estilo, self.humor, self.fluxo
        if e == BOLHA:
            sx, sy, dy = 1 + .022 * sin(t * 2.4), 1 - .022 * sin(t * 2.4), s * .015 * sin(t * 1.2)
        elif e == QUADRADINHO:
            f = t % 2.8
            if f < .55:
                h = sin(f / .55 * math.pi)
                dy, sx, sy = -s * .09 * h, 1 - .025 * h, 1 + .03 * h
            elif f < .85:
                h = sin((f - .55) / .30 * math.pi)
                sx, sy = 1 + .05 * h, 1 - .06 * h
        elif e == PILHA:
            if fluxo > 0:
                dx = s * .012 * sin(t * 34) * (1 if sin(t * 2.2) > .3 else 0)
            giro = 2.2 * sin(t * 1.3)
        elif e == GATINHO:
            sy, sx = 1 + .02 * sin(t * 2), 1 - .01 * sin(t * 2)
            giro = 4 * sin(t * .7) * abs(sin(t * .35))
        elif e == CORACAO:
            ritmo = .75 if humor == PREOCUPADO else .95 if fluxo > 0 else 1.4
            f = (t % ritmo) / ritmo
            bate = sin(f / .15 * math.pi) if f < .15 else \
                .6 * sin((f - .2) / .15 * math.pi) if .2 < f < .35 else 0
            sx = sy = 1 + .06 * bate
            pe = cy
        elif e == NUVEM:
            sx, sy = 1 + .02 * sin(t * 1.6), 1 - .015 * sin(t * 1.6)
            dx, dy = s * .06 * sin(t * .9), s * .04 * sin(t * 1.8)
        elif e == FANTASMA:
            dy, giro = s * .08 * sin(t * 2), 3.5 * sin(t * 1.1)
        elif e == CAFE:
            giro = 1.6 * sin(t * 2.6) * (.4 + .6 * abs(sin(t * .5)))
            pe = cy + s * 1.15
        elif e == ROBO:
            f = sin(t * 1.7)
            giro = 3 if f > .5 else -3 if f < -.5 else f * 6
        elif e == PLANETA:
            dx, dy = s * .04 * cos(t * .8), s * .04 * sin(t * .8)
        elif e == LAMPADA:
            giro, pe = 4.5 * sin(t * 1.5), cy - s * 1.1
        v = self.especial
        if v is not None:
            forca = math.sin(v * math.pi)
            if e == QUADRADINHO:  # salto mortal
                q = min(1.0, max(0.0, (v - .1) / .6))
                giro += 360 * q * q * (3 - 2 * q)
                dy -= s * .28 * math.sin(q * math.pi)
                pe = cy
            elif e == CORACAO:
                sx, sy = sx + .12 * forca * abs(sin(v * 18)), sy + .12 * forca * abs(sin(v * 18))
            elif e == FANTASMA and v > .55:  # aparece maior: buu!
                q = math.sin((v - .55) / .45 * math.pi)
                sx, sy = sx + .14 * q, sy + .14 * q
            elif e == GATINHO:
                giro += 7 * forca * sin(v * 14)
        if humor == DORMINDO:
            sx, sy, dx, dy, giro, pe = 1, 1 + .012 * sin(t * 1.3), 0, 0, 0, cy + s
        if self.solto:  # flutua, e se inclina para onde vai
            dy += s * .09 * sin(t * 1.9)
            dx += s * .025 * sin(t * 1.1)
            giro += self._inclina * 8 + 1.5 * sin(t * 1.3)
        sx *= 1 + .07 * self.pulo * sin(self.pulo * 14)
        sy *= 1 - .07 * self.pulo * sin(self.pulo * 14)
        p.translate(dx, dy)
        p.translate(cx, pe)
        p.rotate(giro)
        p.scale(sx, sy)
        p.translate(-cx, -pe)

    def _halo(self, p, t, cx, cy, s) -> None:
        if not self.valido:
            return
        forca = .26 + .10 * sin(t * 4) if self.fluxo > 0 else \
            .20 + .16 * max(0, sin(t * 5)) if self.humor == PREOCUPADO else .13 + .03 * sin(t * 1.5)
        alcance = s * 1.45
        g = QRadialGradient(QPointF(cx, cy), alcance)
        g.setColorAt(0, _a(self.cor, forca))
        g.setColorAt(.65, _a(self.cor, forca * .5))
        g.setColorAt(1, _a(self.cor, 0))
        p.setPen(Qt.PenStyle.NoPen)
        p.setBrush(g)
        p.drawEllipse(QPointF(cx, cy), alcance, alcance)

    def _energia(self, p, frente, t, cx, cy, s) -> None:
        """Faíscas entrando (carregando), saindo (na bateria) ou estrelinhas (cheia)."""
        largura, altura = self._tam
        longe_x = min(largura / 2 - 8, s * 1.75)
        longe_y = min(altura / 2 - 4, s * 1.3)
        fluxo = self.fluxo
        if fluxo and self.valido:
            n = 16 if fluxo > 0 else 8
            for i in range(0 if frente else 1, n, 2):
                v = (t * (.75 if fluxo > 0 else .32) + i * .618) % 1
                ang = i * 2.399 + (v * 1.1 if fluxo > 0 else -v * .5)
                q = 1 - v * v if fluxo > 0 else v
                rx = s * 1.02 + (longe_x - s * 1.02) * q
                ry = s * 1.02 + (longe_y - s * 1.02) * q
                x, y = cx + rx * cos(ang), cy + ry * sin(ang)
                forca = min(1, v * 3) if fluxo > 0 else 1 - v
                volta = ang - .16 if fluxo > 0 else ang + .08
                q2 = min(1, q + .22) if fluxo > 0 else max(0, q - .14)
                rx2 = s * 1.02 + (longe_x - s * 1.02) * q2
                ry2 = s * 1.02 + (longe_y - s * 1.02) * q2
                _linha(p, _a(self.cor if i % 4 < 2 else self.cor2, forca * .75), s * .028,
                       x, y, cx + rx2 * cos(volta), cy + ry2 * sin(volta))
                _circulo(p, _a(self.cor, forca), x, y, s * (.022 + .01 * (i % 3)))
            if fluxo > 0 and frente:
                for i in range(2):
                    v = (t * .7 + i * .5) % 1
                    lado = -1 if i == 0 else 1
                    x = cx + lado * (longe_x * .92 - (longe_x * .92 - s * .9) * v)
                    y = cy - longe_y * .75 + longe_y * .45 * v * v
                    _raio(p, x, y, s * .11 * (1 - v * .35), _a(tema.AMARELO, sin(v * math.pi)))
        if frente and self.valido and self.humor == FELIZ and self.alvo >= 99:
            for i in range(9):
                v = (t * .55 + i * .37) % 1
                ang = i * 2.399
                _brilhinho(p, cx + longe_x * .86 * cos(ang), cy + longe_y * .9 * sin(ang),
                           s * .10 * sin(v * math.pi), _a(tema.AMARELO if i % 2 == 0 else self.cor, .95))

    def _desenhar_arco(self, p, t, anel: _Anel, esp: float) -> None:
        _riscar(p, alfa(tema.TINTA, 0x17), esp, anel.trecho(0, anel.total))
        if not self.valido:
            return
        feito = anel.total * max(.01, self.nivel / 100)
        trecho = anel.trecho(0, feito)
        _riscar(p, _a(self.cor, .18 + (.12 * (1 + sin(t * 6)) if self.fluxo > 0 else 0)), esp * 1.9, trecho)
        _riscar(p, self.cor, esp, trecho)
        if not self.fluxo:
            return
        for i in range(3):
            v = (t * .45 + i / 3) % 1
            fim = v * feito if self.fluxo > 0 else (1 - v) * feito
            _riscar(p, _branco(sin(v * math.pi) * .85), esp * .5, anel.trecho(fim - anel.total * .05, fim))

    def _liquido(self, p, t, corpo: QPainterPath, cx, cy, s) -> None:
        limites = corpo.boundingRect()
        base, alt = limites.bottom(), limites.height()
        y = base - alt * self.nivel / 100
        onda = 2 if self.nivel >= 99 or self.nivel <= 1 else \
            s * (.035 + .09 * self.agitacao + (.02 if self.fluxo > 0 else 0))
        esq, larg = limites.left() - 4, limites.width() + 8
        inclina = s * .06 * self.agitacao * sin(t * 7)
        if self.nivel > 0:
            for camada in range(2):
                o = QPainterPath(QPointF(esq, base + s))
                for i in range(41):
                    fase = i / 6.5 + t * (2.1 if camada == 0 else 3.0) * (-.6 if self.fluxo < 0 else 1) + camada * 2.2
                    o.lineTo(esq + larg * i / 40, y + onda * sin(fase) + inclina * (i / 20 - 1))
                o.lineTo(esq + larg, base + s)
                o.closeSubpath()
                a = (0x33 if camada == 0 else 0x80) if tema.claro else (0x55 if camada == 0 else 0xE0)
                g = QLinearGradient(limites.left(), limites.top(), limites.right(), base)
                g.setColorAt(0, alfa(self.cor, a))
                g.setColorAt(1, alfa(self.cor2, a))
                p.fillPath(o.intersected(corpo), g)
        p.save()
        p.setClipPath(corpo, Qt.ClipOperation.IntersectClip)
        if self.fluxo > 0:
            for i in range(3):
                v = (t * .6 + i / 3) % 1
                yy = y - (y - limites.top()) * v
                c = QPainterPath()
                for k in range(31):
                    x, h = esq + larg * k / 30, yy + onda * sin(k / 5 + t * 3 + i)
                    (c.lineTo if k else c.moveTo)(x, h)
                _riscar(p, _a(self.cor, .55 * (1 - v)), s * .03, c)
            for i in range(9):
                v = (t * (.22 + i * .025) + i * .37) % 1
                _circulo(p, _branco(.55 * (1 - v)), cx + s * .66 * sin(i * 2.4) + s * .03 * sin(t * 3 + i),
                         base - (base - y) * v, s * (.016 + .01 * (i % 3)))
            if self.estilo == PILHA:
                for i in range(4):
                    h = base - (base - y) * ((t * .5 + i * .25) % 1)
                    p.fillRect(_retangulo(limites.left(), h - s * .05, limites.right(), h), _branco(.18))
        _arco(p, QColor(38, 48, 102, 26) if tema.claro else QColor(255, 255, 255, 64), s * .04,
              _retangulo(cx - s * .74, cy - s * .70, cx + s * .74, cy + s * .78), 200, 40 + 4 * sin(t))
        p.restore()

    def _conteudo(self, p, t, cx, cy, s) -> None:
        tinta = tema.BRANCO if tema.claro else QColor(255, 255, 255)
        e = self.estilo
        numero = f"{round(self.nivel)}%" if self.valido else "--"
        self._escrever(p, numero, cx, cy + s * _NUMERO[e], s * _LETRA[e], QFont.Weight.Bold, tinta)
        y = cy + s * _ROSTO[e]
        self._rosto(p, t, tinta, cx, y, s * _CARA[e])
        if e == GATINHO:
            by = y + s * .08
            for lado in (-1, 1):
                for k in range(2):
                    mexe = s * .03 * sin(t * 5 + k * 1.5 + lado)
                    _linha(p, tinta, s * .022, cx + lado * s * .47, by + k * s * .08,
                           cx + lado * s * .70, by - s * .03 + k * s * .15 + mexe)

    def _escrever(self, p, texto, x, y, tamanho, peso, cor) -> None:
        f = tema.fonte(tamanho, peso)
        p.setFont(f)
        p.setPen(cor)
        p.drawText(QPointF(x - QFontMetricsF(f).horizontalAdvance(texto) / 2, y), texto)

    def _rosto(self, p, t, tinta, x0, y0, base) -> None:
        olho_x, u = base * .24, base * .052
        piscando = t % 4.2 < .14
        humor = self.humor
        if self.andando:
            olhar = u * .9 * self.andando  # olha para onde vai
        else:
            olhar = u * .7 * (1 if sin(t * 1.9) > 0 else -1) if humor == ATENTO else u * .25 * sin(t * .8)
        boca = sin(t * 3) * .12
        for lado in (-1, 1):
            x = x0 + lado * olho_x
            if humor == DORMINDO or piscando:
                _linha(p, tinta, u * .6, x - u, y0, x + u, y0)
            elif humor == CARREGANDO:
                _arco(p, tinta, u * .6, _retangulo(x - u * 1.2, y0 - u * .6, x + u * 1.2, y0 + u * 1.6), 200, 140)
            elif self.estilo == ROBO:
                _redondo(p, tinta, _retangulo(x + olhar - u, y0 - u, x + olhar + u, y0 + u), u * .35)
            else:
                _circulo(p, tinta, x + olhar, y0, u)
            _oval(p, alfa(tema.ROSA, 0xCC if humor == CARREGANDO else 0x99),
                  _retangulo(x + lado * u * 1.4 - u * 1.2, y0 + u * 1.4, x + lado * u * 1.4 + u * 1.2, y0 + u * 2.8))
        by = y0 + u * 1.5
        c = QPainterPath()
        if humor == PREOCUPADO:
            c.moveTo(x0 - u * 1.5, by + u)
            c.quadTo(x0, by - u * (.6 + boca * 3), x0 + u * 1.5, by + u)
        elif humor == ATENTO:
            c.moveTo(x0 - u, by + u * .4)
            c.lineTo(x0 + u, by + u * .4)
        elif humor == DORMINDO:
            r = u * (.55 + .12 * sin(t * 1.3))
            c.addEllipse(QPointF(x0, by + u * .5), r, r)
        else:
            c.moveTo(x0 - u * 1.5, by - u * .1)
            c.quadTo(x0, by + u * (1.9 + (boca * 4 if humor == CARREGANDO else 0)), x0 + u * 1.5, by - u * .1)
        _riscar(p, tinta, u * .6, c)
        if humor == DORMINDO:
            for i in range(3):
                v = (t * .4 + i / 3) % 1
                self._escrever(p, "z", x0 + olho_x + u * (2.5 + 4 * v), y0 - u * (.5 + 6 * v),
                               u * (1.8 + 1.8 * v), QFont.Weight.Medium, _a(tema.SUAVE, sin(v * math.pi)))
        if humor == PREOCUPADO:
            v = (t * .7) % 1
            x, y = x0 + olho_x + u * 3.6, y0 - u * 2.5 + u * 4 * v
            g = QPainterPath(QPointF(x, y - u * 1.6))
            g.quadTo(x + u * 1.2, y + u * .6, x, y + u * .8)
            g.quadTo(x - u * 1.2, y + u * .6, x, y - u * 1.6)
            p.fillPath(g, _a(tema.AZUL, 1 - v * v))

    def _especial(self, p, frente, v, cx, cy, s, corpo) -> None:
        """O efeito que só esse bichinho tem. ``v`` vai de 0 a 1."""
        e, forca = self.estilo, math.sin(v * math.pi)
        cor, outra, ouro = self.cor, self.cor2, tema.AMARELO
        if e == BOLHA and frente:
            for i in range(14):
                q = v * 1.7 - i * .05
                if not 0 < q < 1:
                    continue
                ang = i * 2.399
                x, y = cx + s * (.4 + .9 * q) * cos(ang), cy + s * (.3 + .5 * q) * sin(ang) - s * .6 * q
                r = s * (.07 + .05 * (i % 3))
                if q < .82:
                    p.setPen(QPen(_a(cor, .95), s * .028))
                    p.setBrush(_a(outra, .22))
                    p.drawEllipse(QPointF(x, y), r, r)
                    _circulo(p, _branco(.9), x - r * .35, y - r * .35, r * .18)
                else:  # estoura
                    a = (q - .82) / .18
                    for k in range(6):
                        g = k * math.pi / 3
                        _linha(p, _a(cor, 1 - a), s * .025, x + r * (1 + a) * cos(g), y + r * (1 + a) * sin(g),
                               x + r * (1.5 + a) * cos(g), y + r * (1.5 + a) * sin(g))
        elif e == QUADRADINHO and frente and v > .55:
            q = (v - .55) / .45
            cores = (cor, outra, ouro, tema.ROSA, tema.LILAS)
            for i in range(22):
                ang = i * 2.399
                longe = s * (.7 + .8 * q) * (.7 + .3 * ((i * 7) % 5) / 4)
                p.save()
                p.translate(cx + longe * cos(ang), cy + longe * sin(ang) * .8 + s * .5 * q * q)
                p.rotate(i * 37 + q * 420)
                p.fillRect(_retangulo(-s * .05, -s * .025, s * .05, s * .025), _a(cores[i % 5], 1 - q * q))
                p.restore()
        elif e == PILHA and frente:
            quadro = int(v * 40)
            for k in range(4):
                base = k * math.pi / 2 + .6 + v * 2
                c = QPainterPath()
                for i in range(6):
                    longe = s * (.92 + i * .11)
                    g = base + .22 * sin(quadro * 7.3 + k * 3 + i * 2.1)
                    (c.lineTo if i else c.moveTo)(cx + longe * cos(g), cy + longe * sin(g))
                _riscar(p, _a(cor, .45 * forca), s * .1, c)
                _riscar(p, _branco(forca if (quadro + k) % 3 else .25 * forca), s * .032, c)
        elif e == GATINHO and frente:
            for i in range(3):
                g = v * 5 + i * 2.1
                x, y = cx + s * 1.3 * cos(g), cy + s * .75 * sin(g)
                lado = -1 if sin(g) < 0 else 1
                _oval(p, _a(outra if i % 2 else tema.AZUL, forca),
                      _retangulo(x - s * .14, y - s * .075, x + s * .14, y + s * .075))
                c = QPainterPath(QPointF(x + lado * s * .11, y))
                c.lineTo(x + lado * s * .25, y - s * .09)
                c.lineTo(x + lado * s * .25, y + s * .09)
                c.closeSubpath()
                p.fillPath(c, _a(outra if i % 2 else tema.AZUL, forca))
                _circulo(p, _branco(forca), x - lado * s * .07, y - s * .015, s * .02)
            self._escrever(p, "miau!", cx + s * .75, cy - s * (.95 + .25 * v), s * .26, QFont.Weight.Bold,
                           _a(tema.ROSA, forca))
        elif e == CORACAO and frente:
            for i in range(18):
                ang = i * 2.399
                q = min(1.0, v * 1.5 - (i % 3) * .12)
                if q <= 0:
                    continue
                longe = s * (.55 + 1.05 * (1 - (1 - q) ** 2))
                _coracao(p, cx + longe * cos(ang), cy + longe * sin(ang) * .85,
                         s * (.07 + .03 * (i % 3)), _a(tema.ROSA if i % 2 else tema.VERMELHO, 1 - q * q))
        elif e == NUVEM and not frente:
            abre = min(1.0, v * 2.2)
            apaga = min(1.0, (1 - v) * 4)
            cores = (0xFF6F8B, 0xFF9466, 0xFFC566, 0x35E0A1, 0x52C7FF, 0xA594FF)
            for i, rgb in enumerate(cores):
                r = s * (1.45 - i * .09)
                _arco(p, _a(QColor(0xFF000000 | rgb), apaga), s * .09,
                      _retangulo(cx - r, cy - r * .85, cx + r, cy + r * 1.15), 180, 180 * abre)
        elif e == FANTASMA and frente and v > .55:
            q = (v - .55) / .45
            self._escrever(p, "buu!", cx - s * .85, cy - s * (.85 + .35 * q), s * (.24 + .14 * q),
                           QFont.Weight.Bold, _a(tema.LILAS, math.sin(q * math.pi)))
        elif e == CAFE and frente:
            c = QPainterPath(QPointF(0, .9))
            c.cubicTo(-1.5, -.1, -.65, -1.15, 0, -.4)
            c.cubicTo(.65, -1.15, 1.5, -.1, 0, .9)
            tam = s * (.18 + .28 * v)
            desenho = QTransform().translate(cx - s * .1, cy - s * (.8 + .55 * v)).scale(tam, tam).map(c)
            _riscar(p, _a(tema.SUAVE, forca * .45), s * .13, desenho)
            _riscar(p, _branco(forca), s * .045, desenho)
            for i in range(10):
                q = (v * 2 + i * .1) % 1
                x = cx + s * (-.6 + .12 * i) + s * .3 * (i - 4.5) / 5 * q
                _circulo(p, _a(tema.AMARELO, forca * (1 - q)), x, cy - s * (.55 + .9 * q - 1.0 * q * q),
                         s * .035)
        elif e == ROBO and frente:
            limites = corpo.boundingRect()
            h = limites.top() + limites.height() * (1 - abs((v * 3) % 2 - 1))
            p.save()
            p.setClipPath(corpo, Qt.ClipOperation.IntersectClip)
            p.fillRect(_retangulo(limites.left(), h - s * .13, limites.right(), h + s * .13), _a(tema.VERDE, .25 * forca))
            _linha(p, _a(tema.VERDE, forca), s * .035, limites.left(), h, limites.right(), h)
            p.restore()
            for i in range(10):
                q = (v * 1.6 + i * .137) % 1
                lado = -1 if i % 2 else 1
                self._escrever(p, str((i + int(v * 12)) % 2), cx + lado * s * (1.12 + .1 * (i % 3)),
                               cy + s * (.9 - 1.9 * q), s * .2, QFont.Weight.Bold,
                               _a(tema.VERDE, forca * (1 - q * q)))
        elif e == PLANETA:
            g = v * math.pi * 4 - math.pi / 2
            if (sin(g) >= 0) != frente:
                return
            x, y = cx + s * 1.3 * cos(g), cy + s * .55 * sin(g) - s * .15
            for i in range(1, 9):  # rastro de fogo
                a = g - i * .11
                _circulo(p, _a(tema.AMARELO if i < 4 else tema.VERMELHO, forca * (1 - i / 9)),
                         cx + s * 1.3 * cos(a), cy + s * .55 * sin(a) - s * .15, s * .06 * (1 - i / 12))
            p.save()
            p.translate(x, y)
            p.rotate(math.degrees(math.atan2(.55 * cos(g), -1.3 * sin(g))))
            _redondo(p, _branco(forca), _retangulo(-s * .12, -s * .065, s * .12, s * .065), s * .065)
            _circulo(p, _a(tema.AZUL, forca), s * .03, 0, s * .032)
            for lado in (-1, 1):
                asa = QPainterPath(QPointF(-s * .1, lado * s * .05))
                asa.lineTo(-s * .17, lado * s * .15)
                asa.lineTo(-s * .02, lado * s * .06)
                p.fillPath(asa, _a(tema.VERMELHO, forca))
            p.restore()
        elif e == LAMPADA:
            if not frente:
                alcance = s * 1.7
                g = QRadialGradient(QPointF(cx, cy - s * .15), alcance)
                g.setColorAt(0, _a(ouro, .75 * forca))
                g.setColorAt(1, _a(ouro, 0))
                p.setPen(Qt.PenStyle.NoPen)
                p.setBrush(g)
                p.drawEllipse(QPointF(cx, cy - s * .15), alcance, alcance)
                for i in range(12):
                    a = i * math.pi / 6 + v * 1.5
                    longe = s * (1.25 + .35 * forca * (1 if i % 2 else .6))
                    _linha(p, _a(ouro, forca), s * .05, cx + s * 1.08 * cos(a), cy - s * .15 + s * 1.08 * sin(a),
                           cx + longe * cos(a), cy - s * .15 + longe * sin(a))
            else:
                self._escrever(p, "!", cx + s * .9, cy - s * (.8 + .3 * forca), s * .55, QFont.Weight.Bold,
                               _a(ouro, forca))

    def _enfeite(self, p, frente, t, cx, cy, s, limites) -> None:
        """Detalhes próprios de cada modelo: atrás do corpo ou por cima."""
        e, valido, fluxo = self.estilo, self.valido, self.fluxo
        destaque = self.cor if valido else tema.FRACO
        neutro = alfa(tema.TINTA, 0x55)
        if e == BOLHA and frente:
            for i in range(3):
                g = t * (.7 + i * .15) + i * 2.1
                _circulo(p, _a(destaque, .55), cx + s * 1.2 * cos(g), cy + s * 1.1 * sin(g), s * (.035 + .012 * i))
        elif e == QUADRADINHO and not frente and not self.solto:
            f = t % 2.8
            h = sin(f / .55 * math.pi) if f < .55 and self.humor != DORMINDO else 0
            _oval(p, alfa(tema.TINTA, 0x16), _retangulo(cx - s * (.7 - .2 * h), cy + s * (1.12 + .09 * h),
                                                       cx + s * (.7 - .2 * h), cy + s * (1.22 + .09 * h)))
        elif e == PILHA and frente:
            for i in range(3 if fluxo > 0 else 0):
                v = (t * .5 + i / 3) % 1
                x = cx + s * (1.02 if i == 1 else -1.02) + s * .08 * sin(v * 7 + i)
                y, q = cy + s * (.7 - 1.5 * v), s * .07
                cor = _a(destaque, sin(v * math.pi))
                _linha(p, cor, s * .04, x - q, y, x + q, y)
                _linha(p, cor, s * .04, x, y - q, x, y + q)
            if valido:
                _circulo(p, _a(destaque, .35 + .35 * sin(t * 4)), cx, cy - s * 1.2, s * .045)
        elif e == GATINHO and not frente:
            bal = sin(t * (.8 if self.humor == DORMINDO else 2.4))
            c = QPainterPath(QPointF(cx + s * .55, cy + s * .78))
            c.cubicTo(cx + s * 1.30, cy + s * 1.02, cx + s * (1.45 + .10 * bal), cy + s * .45,
                      cx + s * (1.22 + .22 * bal), cy + s * (.12 - .08 * bal))
            _riscar(p, _a(destaque, .9), s * .13, c)
        elif e == CORACAO and frente and valido:
            for i in range(5):
                v = (t * (.55 if fluxo > 0 else .28) + i * .23) % 1
                lado = -1 if i % 2 == 0 else 1
                _coracao(p, cx + lado * s * (1.05 + .18 * sin(v * 6 + i)), cy + s * (.75 - 1.7 * v),
                         s * (.055 + .015 * (i % 3)), _a(tema.ROSA if i % 2 == 0 else destaque, sin(v * math.pi)))
        elif e == NUVEM:
            if not frente:
                if fluxo < 0 or (self.humor == PREOCUPADO and fluxo <= 0):
                    for i in range(6):
                        v = (t * .9 + i * .41) % 1
                        x, y = cx + s * (-.75 + .3 * i), cy + s * (.7 + .55 * v)
                        _linha(p, _a(tema.AZUL, 1 - v), s * .04, x, y, x - s * .03, y + s * .10)
                for i in range(2):
                    v = (t * .09 + i * .5) % 1
                    x, y = cx + s * (-1.5 + 3 * v), cy - s * (.82 - i * .3)
                    cor = alfa(tema.TINTA, round(0x22 * sin(v * math.pi)))
                    _circulo(p, cor, x, y, s * .11)
                    _circulo(p, cor, x + s * .13, y + s * .02, s * .08)
                    _circulo(p, cor, x - s * .12, y + s * .03, s * .07)
            elif fluxo > 0 and t % 1.3 < .3:
                _raio(p, cx - s * .5, cy + s * 1.0, s * .2, tema.AMARELO)
                _raio(p, cx + s * .55, cy + s * .98, s * .15, _a(tema.AMARELO, .8))
        elif e == FANTASMA and not frente:
            for lado in (-1, 1):
                aceno = sin(t * 3 + lado) * .16
                _linha(p, _a(destaque, .9), s * .14, cx + lado * s * .9, cy + s * .28,
                       cx + lado * s * 1.22, cy + s * (.16 - aceno))
            q = .55 - .08 * sin(t * 2)
            if not self.solto:
                _oval(p, alfa(tema.TINTA, 0x14), _retangulo(cx - s * q, cy + s * 1.22, cx + s * q, cy + s * 1.31))
        elif e == CAFE:
            if not frente:
                _arco(p, destaque, s * .11, _retangulo(cx + s * .52, cy - s * .30, cx + s * 1.12, cy + s * .42),
                      -105, 210)
                _linha(p, neutro, s * .08, cx - s * .98, cy + s * 1.16, cx + s * .78, cy + s * 1.16)
            elif valido:
                for i in (-1, 0, 1):
                    v = (t * .45 + (i + 1) * .31) % 1
                    x, y = cx + s * (-.10 + i * .32), cy - s * (.74 + .28 * v)
                    fase = t * 3 + i * 1.7
                    c = QPainterPath(QPointF(x, y))
                    c.cubicTo(x + s * .10 * sin(fase), y - s * .12, x - s * .10 * sin(fase), y - s * .22,
                              x + s * .04 * sin(fase), y - s * .34)
                    _riscar(p, _a(tema.SUAVE, .8 * sin(v * math.pi)), s * .045, c)
                if fluxo > 0:  # café sendo servido
                    fundo = limites.bottom() - limites.height() * self.nivel / 100
                    fim = min(cy - s * .3, fundo)
                    bx, by = cx - s * .78, cy - s * 1.04
                    c = QPainterPath(QPointF(bx, by))
                    for i in range(1, 15):
                        q = i / 14
                        c.lineTo(bx + s * .20 * min(1, q * 2.5) + s * .025 * sin(q * 14 - t * 14) * q,
                                 by + (fim - by) * q)
                    _riscar(p, _a(destaque, .85), s * (.065 + .012 * sin(t * 25)), c)
                    p.save()
                    p.translate(bx, by)
                    p.rotate(28 + 3 * sin(t * 3))
                    p.translate(-bx, -by)
                    _redondo(p, neutro, _retangulo(bx - s * .42, by - s * .13, bx - s * .08, by + s * .10), s * .09)
                    _linha(p, neutro, s * .06, bx - s * .10, by + s * .02, bx, by)
                    p.restore()
                    for i in range(3):
                        v = (t * 1.8 + i / 3) % 1
                        _circulo(p, _a(destaque, 1 - v), cx - s * .58 + s * .22 * (i - 1) * v,
                                 fim - s * .12 * sin(v * math.pi), s * .03)
        elif e == ROBO:
            if not frente:
                for lado in (-1, 1):
                    _redondo(p, neutro, _retangulo(cx + lado * s * 1.07 - s * .09, cy - s * .12,
                                                  cx + lado * s * 1.07 + s * .09, cy + s * .42), s * .07)
                    acesa = valido and (int(t * 3) + (1 if lado > 0 else 0)) % 2 == 0
                    _circulo(p, destaque if acesa else neutro, cx + lado * s * 1.07, cy + s * .15, s * .045)
                ponta = cx + s * .07 * sin(t * 5) * (0 if self.humor == DORMINDO else 1)
                _linha(p, neutro, s * .06, cx, cy - s * .80, ponta, cy - s * 1.04)
                _circulo(p, _a(destaque, .25), ponta, cy - s * 1.06, s * (.17 + .03 * sin(t * 6)))
                _circulo(p, destaque, ponta, cy - s * 1.06, s * .095)
            elif valido:
                for i in range(2):
                    v = (t * .8 + i * .5) % 1
                    q = s * (.2 + .3 * v)
                    r = _retangulo(cx - q, cy - s * 1.06 - q, cx + q, cy - s * 1.06 + q)
                    _arco(p, _a(destaque, 1 - v), s * .035, r, -35, 50)
                    _arco(p, _a(destaque, 1 - v), s * .035, r, 165, 50)
        elif e == PLANETA:
            p.save()
            p.translate(cx, cy + s * .50)
            p.rotate(-14)
            p.translate(-cx, -(cy + s * .50))
            _arco(p, alfa(tema.LILAS, 0xFF if frente else 0x88), s * .065,
                  _retangulo(cx - s * 1.14, cy + s * .27, cx + s * 1.14, cy + s * .73), 0 if frente else 180, 180)
            g = t * 1.3  # a lua passa por trás e pela frente
            if (sin(g) >= 0) == frente:
                _circulo(p, tema.AMARELO, cx + s * 1.14 * cos(g), cy + s * .50 + s * .23 * sin(g), s * .085)
            p.restore()
            if frente:
                for i, (ex, ey) in enumerate(((-1.02, -.72), (.98, -.86), (1.06, .06), (-.90, .98))):
                    _brilhinho(p, cx + s * ex, cy + s * ey, s * .085 * (.6 + .4 * sin(t * 3 + i * 2)), tema.AMARELO)
                v = (t % 3.5) / .8
                if v < 1:
                    x, y = cx - s * 1.4 + s * .9 * v, cy - s * 1.1 + s * .35 * v
                    _linha(p, _a(tema.AMARELO, 1 - v), s * .03, x, y, x - s * .25, y - s * .10)
        elif e == LAMPADA:
            if not frente:
                _linha(p, neutro, s * .085, cx - s * .30, cy + s * 1.04, cx + s * .30, cy + s * 1.04)
                _linha(p, neutro, s * .085, cx - s * .20, cy + s * 1.18, cx + s * .20, cy + s * 1.18)
                if valido:
                    for i in range(6):
                        brilho = .5 + .5 * sin(t * (7 if fluxo > 0 else 2.5) - i * 1.05)
                        g = math.radians(-170 + i * 32)
                        ox, oy, longe = cos(g), sin(g), 1.26 + .10 * brilho
                        _linha(p, _a(tema.AMARELO, .25 + .75 * brilho), s * .06,
                               cx + ox * s * 1.13, cy - s * .14 + oy * s * 1.05,
                               cx + ox * s * longe, cy - s * .14 + oy * s * (longe - .1))
            elif fluxo > 0:
                c = QPainterPath(QPointF(cx - s * .28, cy + s * .72))
                for i in range(1, 7):
                    c.lineTo(cx - s * .28 + s * .56 * i / 6,
                             cy + s * (.66 + (.06 if i % 2 == 0 else -.06) * sin(t * 30 + i)))
                _riscar(p, _a(tema.AMARELO, .9), s * .03, c)


class MascoteWidget(QWidget):
    """O mascote animado dentro da janela (ou parado, na escolha do modelo)."""

    def __init__(self, modelo: int = 0, parado: bool = False) -> None:
        super().__init__()
        self.mascote = Mascote(modelo, parado)
        self.setMinimumSize(60, 60)
        self._relogio = anima.relogio(self, self.update)

    def showEvent(self, e) -> None:
        if not self.mascote.parado:
            self._relogio.start(anima.quadro_ms())

    def hideEvent(self, e) -> None:
        self._relogio.stop()

    def mousePressEvent(self, e) -> None:
        self.mascote.cutucar()

    custo = 0.0  # ms por desenho, suavizado

    def paintEvent(self, e) -> None:
        inicio = time.monotonic()
        p = QPainter(self)
        self.mascote.pintar(p, self.width(), self.height(), inicio)
        p.end()
        self.custo += ((time.monotonic() - inicio) * 1000 - self.custo) * .1
        if self._relogio.isActive():
            ritmo = anima.intervalo(self.custo)
            if ritmo != self._relogio.interval():
                self._relogio.setInterval(ritmo)

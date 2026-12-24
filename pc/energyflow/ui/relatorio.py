"""Relatório em PDF dos últimos 30 dias: resumo, gráfico, dia a dia e eventos."""

from __future__ import annotations

import time

from PySide6.QtCore import QMarginsF, QPointF, QRectF, Qt
from PySide6.QtGui import QColor, QPageLayout, QPageSize, QPainter, QPainterPath, QPdfWriter, QPen

from ..nucleo import eventos
from ..nucleo.detector import porcentagem
from ..nucleo.eixo import DIA
from ..nucleo.estado import Estado, duracao
from . import tema
from .graficos import fuso

# papel é sempre claro, qualquer que seja o tema do app
TINTA, SUAVE, LINHA = QColor("#1C2244"), QColor("#59628B"), QColor("#D9DCEC")
VERDE, AZUL, AMARELO = QColor("#10B57E"), QColor("#1E9BEA"), QColor("#E9940F")
LARGURA, ALTURA = 760, 1090  # A4 em unidades do desenho
NOMES = {eventos.QUEDA: "Caiu a energia", eventos.VOLTOU: "A energia voltou",
         eventos.CHEIA: "Bateria carregada", eventos.BAIXA: "Bateria baixa",
         eventos.SEM_SINAL: "Perdeu o sinal do nobreak", eventos.SINAL: "O sinal voltou"}


def _br(mv: float) -> str:
    return f"{mv / 1000:.2f} V".replace(".", ",")


class _Folha:
    def __init__(self, caminho: str) -> None:
        self.pdf = QPdfWriter(caminho)
        self.pdf.setPageSize(QPageSize(QPageSize.PageSizeId.A4))
        self.pdf.setPageMargins(QMarginsF(12, 12, 12, 12), QPageLayout.Unit.Millimeter)
        self.pdf.setTitle("Relatório do nobreak - EnergyFlow")
        self.pdf.setCreator("EnergyFlow")
        self.p = QPainter()
        if not self.p.begin(self.pdf):
            raise OSError("não deu para criar o arquivo (ele está aberto em outro programa?)")
        self._escalar()
        self.y = 0.0
        self.pagina = 1

    def _escalar(self) -> None:
        self.p.scale(self.pdf.width() / LARGURA, self.pdf.width() / LARGURA)
        self.p.setRenderHint(QPainter.RenderHint.Antialiasing)
        self.limite = self.pdf.height() * LARGURA / self.pdf.width() - 30

    def texto(self, x, y, texto, tam=12, cor=TINTA, peso=400) -> None:
        f = tema.fonte(tam, peso)
        self.p.setFont(f)
        self.p.setPen(cor)
        self.p.drawText(QPointF(x, y), texto)

    def rodape(self) -> None:
        self.texto(0, self.limite + 26, f"EnergyFlow · © MorfyLabs · página {self.pagina}", 10, SUAVE)

    def caber(self, altura: float) -> bool:
        """Abre outra página se o que vem não couber; devolve True se abriu."""
        if self.y + altura <= self.limite:
            return False
        self.rodape()
        self.p.resetTransform()
        self.pdf.newPage()
        self._escalar()
        self.pagina += 1
        self.y = 10
        return True

    def tabela(self, titulo: str, colunas: list[tuple[str, int]], linhas: list[list[str]]) -> None:
        def cabecalho() -> None:
            for nome, x in colunas:
                self.texto(x, self.y + 14, nome, 10, SUAVE, 600)
            self.p.setPen(QPen(LINHA, 1))
            self.p.drawLine(QPointF(0, self.y + 20), QPointF(LARGURA, self.y + 20))
            self.y += 22
        self.caber(80)
        self.texto(0, self.y + 26, titulo, 16, TINTA, 600)
        self.y += 36
        cabecalho()
        if not linhas:
            self.texto(0, self.y + 16, "Nada neste período.", 12, SUAVE)
            self.y += 24
        for linha in linhas:
            if self.caber(20):
                cabecalho()
            for (_, x), texto in zip(colunas, linha):
                self.texto(x, self.y + 15, texto, 11)
            self.y += 20
        self.y += 14


def gerar(caminho: str, estado: Estado, logo=None) -> None:
    agora = int(time.time())
    hoje = (agora + fuso()) // DIA * DIA - fuso()
    de = hoje - 29 * DIA
    banco = estado.banco
    pontos = banco.agrupado(de, agora + 1, 3600, fuso())
    lista = banco.eventos_desde(de)
    intervalos = eventos.na_bateria(lista, agora, estado.na_bateria())
    folha = _Folha(caminho)
    p = folha.p
    if logo is not None:
        p.drawPixmap(QRectF(0, 0, 56, 56), logo, QRectF(logo.rect()))
    folha.texto(70, 26, "Relatório do nobreak", 24, TINTA, 700)
    folha.texto(70, 48, f"Últimos 30 dias, até {time.strftime('%d/%m/%Y %H:%M', time.localtime(agora))}"
                        + (" · DADOS DE EXEMPLO" if estado.demo else ""), 12, SUAVE)
    if estado.conectado:
        folha.texto(0, 84, f"Agora: {estado.porcento}% · {_br(estado.volts * 1000)} · {estado.nome()}",
                    13, TINTA, 600)

    total = sum(x.med for x in pontos)
    quedas = [f - i for i, f in intervalos]
    cartoes = (("Tensão média", _br(total / len(pontos)) if pontos else "--"),
               ("Mínima", _br(min(x.min for x in pontos)) if pontos else "--"),
               ("Máxima", _br(max(x.max for x in pontos)) if pontos else "--"),
               ("Quedas", str(eventos.quedas(lista, de, agora + 1))),
               ("Na bateria", duracao(eventos.somar(intervalos, de, agora))),
               ("Maior queda", duracao(max(quedas, default=0))))
    for i, (nome, valor) in enumerate(cartoes):
        x = i * (LARGURA + 8) / 6
        p.setPen(QPen(LINHA, 1))
        p.setBrush(QColor("#F6F7FC"))
        p.drawRoundedRect(QRectF(x, 98, (LARGURA - 40) / 6, 56), 10, 10)
        folha.texto(x + 10, 118, nome, 10, SUAVE)
        folha.texto(x + 10, 142, valor, 15, TINTA, 600)

    folha.texto(0, 192, "Tensão", 16, TINTA, 600)
    a = QRectF(46, 204, LARGURA - 50, 200)
    if pontos:
        menor = min(x.med for x in pontos) - 100
        maior = max(x.med for x in pontos) + 100

        def px(t):
            return a.left() + a.width() * (t - de) / max(1, agora - de)

        def py(mv):
            return a.bottom() - a.height() * (mv - menor) / max(1, maior - menor)
        for ini, fim in intervalos:
            esquerda = max(a.left(), px(ini))
            p.fillRect(QRectF(esquerda, a.top(), max(1.5, px(fim) - esquerda), a.height()), QColor(233, 148, 15, 60))
        for k in range(5):
            mv = menor + (maior - menor) * k / 4
            p.setPen(QPen(LINHA, 1))
            p.drawLine(QPointF(a.left(), py(mv)), QPointF(a.right(), py(mv)))
            folha.texto(0, py(mv) + 4, _br(mv), 10, SUAVE)
        linha, anterior = QPainterPath(), None
        for ponto in pontos:
            q = QPointF(px(min(agora, ponto.t + 1800)), py(ponto.med))
            if anterior is None or ponto.t - anterior > 2 * 3600:
                linha.moveTo(q)
            else:
                linha.lineTo(q)
            anterior = ponto.t
        p.strokePath(linha, QPen(AZUL, 1.6))
        for k in range(6):
            t = de + (agora - de) * k // 5
            folha.texto(min(px(t) - 12, LARGURA - 30), a.bottom() + 16, time.strftime("%d/%m", time.localtime(t)),
                        10, SUAVE)
    else:
        folha.texto(a.left(), a.center().y(), "Sem histórico neste período.", 12, SUAVE)
    folha.texto(a.left(), a.bottom() + 34, "Faixa amarela: na bateria.", 10, SUAVE)
    folha.y = a.bottom() + 40

    dias = []
    for i in range(30):
        inicio = hoje - i * DIA
        grupo = banco.agrupado(inicio, inicio + DIA, DIA, fuso())
        if grupo:
            d = grupo[0]
            dias.append([time.strftime("%d/%m/%Y", time.localtime(inicio)), _br(d.med), _br(d.min),
                         f"{porcentagem(d.min / 1000)}%", str(eventos.quedas(lista, inicio, inicio + DIA)),
                         duracao(eventos.somar(intervalos, inicio, inicio + DIA))])
    folha.tabela("Dia a dia", [("Dia", 0), ("Média", 150), ("Mínima", 270), ("Menor carga", 390),
                               ("Quedas", 510), ("Na bateria", 620)], dias)
    folha.tabela("Eventos", [("Quando", 0), ("O que aconteceu", 190), ("Tensão", 560)],
                 [[time.strftime("%d/%m/%Y %H:%M", time.localtime(e.t)), NOMES[e.tipo],
                   _br(e.mv) if e.mv else "--"] for e in reversed(lista)])
    folha.rodape()
    p.end()

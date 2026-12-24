"""Por onde o mascote solto anda e quando ele se esconde. Só contas, sem Qt nem Windows."""

from __future__ import annotations

import math
import random
from typing import NamedTuple


class Area(NamedTuple):
    x: float
    y: float
    l: float  # largura
    a: float  # altura

    def dentro(self, x: float, y: float, meia_l: float, meia_a: float) -> tuple[float, float]:
        """O ponto mais perto de (x, y) em que o mascote cabe inteiro na área."""
        return (min(max(x, self.x + meia_l), max(self.x + meia_l, self.x + self.l - meia_l)),
                min(max(y, self.y + meia_a), max(self.y + meia_a, self.y + self.a - meia_a)))

    def contem(self, x: float, y: float) -> bool:
        return self.x <= x < self.x + self.l and self.y <= y < self.y + self.a


def area_de(areas: list[Area], x: float, y: float) -> Area:
    """A tela onde está o ponto; se nenhuma (monitor desligado), a mais próxima."""
    for a in areas:
        if a.contem(x, y):
            return a
    return min(areas, key=lambda a: math.dist((x, y), (a.x + a.l / 2, a.y + a.a / 2)))


class Passeio:
    VELOCIDADE = 70.0  # pixels por segundo

    def __init__(self, x: float, y: float, meia_l: float, meia_a: float,
                 sorte: random.Random | None = None) -> None:
        self.x, self.y = x, y
        self.meia_l, self.meia_a = meia_l, meia_a
        self.sorte = sorte or random.Random()
        self.destino: tuple[float, float] | None = None
        self.descanso = 2.0
        self.parado = False  # "ficar parado aqui"
        self.seguindo = False  # "seguir o mouse"
        self.arrastando = False
        self.direcao = 0  # -1 esquerda, 1 direita, 0 parado
        self.ritmo = 0.0  # velocidade atual: parte devagar e freia ao chegar

    def pegar(self) -> None:
        self.arrastando, self.destino, self.direcao, self.ritmo = True, None, 0, 0.0

    def mover(self, x: float, y: float) -> None:
        self.x, self.y = x, y

    def soltar(self, areas: list[Area]) -> None:
        self.arrastando = False
        self.prender(areas)
        self.descanso = 8.0  # fica um pouco onde foi colocado

    def prender(self, areas: list[Area]) -> None:
        if areas:
            self.x, self.y = area_de(areas, self.x, self.y).dentro(
                self.x, self.y, self.meia_l, self.meia_a)

    def passo(self, dt: float, areas: list[Area], pode_andar: bool = True,
              mouse: tuple[float, float] | None = None) -> bool:
        """Anda um pouco; devolve True enquanto está em movimento."""
        self.direcao = 0
        if self.arrastando or not areas:
            return False
        antes = (self.x, self.y)
        self.prender(areas)
        if not pode_andar:
            self.destino = None
            return antes != (self.x, self.y)
        velocidade = self.VELOCIDADE
        if self.seguindo and mouse:
            # para um pouco antes do ponteiro, para não ficar embaixo dele
            if math.dist((self.x, self.y), mouse) <= self.meia_l * 1.6:
                return False
            self.destino, velocidade = mouse, velocidade * 3
        elif self.parado:
            self.destino = None
            return False
        elif self.destino is None:
            self.descanso -= dt
            if self.descanso > 0:
                return False
            self.destino = self._sortear(areas)
        tx, ty = self.destino
        dx, dy = tx - self.x, ty - self.y
        distancia = math.hypot(dx, dy)
        alvo = min(velocidade, max(velocidade * 0.15, distancia * 2.0))  # freia perto do destino
        self.ritmo += (alvo - self.ritmo) * (1 - math.exp(-dt * 5))
        passo = self.ritmo * dt
        if distancia <= max(passo, 0.5):
            self.ritmo = 0.0
            self.x, self.y = tx, ty
            self.destino = None
            self.descanso = self.sorte.uniform(1.5, 6.0)
            return True
        self.x += dx / distancia * passo
        self.y += dy / distancia * passo
        self.direcao = 1 if dx > 0 else -1
        return True

    def _sortear(self, areas: list[Area]) -> tuple[float, float]:
        """Quase sempre de um lado para o outro; às vezes muda de altura ou de tela."""
        tela = area_de(areas, self.x, self.y)
        if len(areas) > 1 and self.sorte.random() < 0.15:
            tela = self.sorte.choice(areas)
        y = self.y
        if self.sorte.random() < 0.35 or not tela.contem(self.x, self.y):
            y = self.sorte.uniform(tela.y, tela.y + tela.a)
        return tela.dentro(self.sorte.uniform(tela.x, tela.x + tela.l), y, self.meia_l, self.meia_a)


class Janela(NamedTuple):
    """Uma janela do Windows, em pixels físicos."""
    monitor: tuple[int, int]  # canto do monitor onde ela está
    cobre: bool  # ocupa o monitor inteiro (com a barra de tarefas)
    classe: str
    visivel: bool = True


AREA_DE_TRABALHO = ("Progman", "WorkerW")
# telas do próprio Windows que cobrem tudo e não são jogo (Iniciar, Alt+Tab)
SISTEMA = AREA_DE_TRABALHO + ("Windows.UI.Core.CoreWindow", "XamlExplorerHostIslandWindow",
                              "MultitaskingViewFrame")


def tela_cheia(foco: Janela | None, d3d: bool, conhecidas: dict) -> set:
    """Monitores com jogo (ou vídeo) em tela cheia.

    ``conhecidas`` guarda {identificador: Janela} já vistas em tela cheia e é atualizada por
    quem chama: um jogo continua valendo depois que você clica em outro monitor.
    """
    ocupados = {j.monitor for j in conhecidas.values() if j.visivel and j.cobre}
    if foco and foco.classe not in SISTEMA:
        if foco.cobre or d3d:
            ocupados.add(foco.monitor)
        else:
            ocupados.discard(foco.monitor)  # você trocou de programa nesse monitor
    return ocupados

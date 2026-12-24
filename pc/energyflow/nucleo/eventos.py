"""Eventos do nobreak e as contas em cima deles (mesma lógica do Evento.java)."""

from __future__ import annotations

from typing import NamedTuple

from .detector import CARREGANDO, DESCARREGANDO, INDEFINIDO

QUEDA, VOLTOU, CHEIA, BAIXA, SEM_SINAL, SINAL = 1, 2, 3, 4, 5, 6


class Evento(NamedTuple):
    t: int  # segundos
    tipo: int
    mv: int


def transicao(em_queda: bool, antes: int, modo: int, cheia: bool, lacuna: bool) -> int:
    """Diz, a cada leitura, se começou (QUEDA) ou terminou (VOLTOU) uma queda; 0 = nada."""
    if not em_queda:
        return QUEDA if modo != antes and modo == DESCARREGANDO else 0
    if modo == CARREGANDO or cheia:
        return VOLTOU
    if not lacuna and antes == DESCARREGANDO and modo == INDEFINIDO:
        return VOLTOU
    return 0


def na_bateria(em_ordem: list[Evento], agora: int, ainda: bool) -> list[tuple[int, int]]:
    """Intervalos (início, fim) na bateria."""
    r: list[tuple[int, int]] = []
    inicio = perdido = -1
    sem_contato = False
    for e in em_ordem:
        if e.tipo == QUEDA:
            if inicio >= 0 and perdido >= 0:
                r.append((inicio, perdido))
            inicio, perdido, sem_contato = e.t, -1, False
        elif e.tipo == VOLTOU and inicio >= 0:
            r.append((inicio, e.t))
            inicio = perdido = -1
        elif e.tipo == SEM_SINAL:
            sem_contato = True
            if inicio >= 0:
                perdido = e.t
        elif e.tipo == SINAL:
            sem_contato = False
    if inicio >= 0:
        if ainda and not sem_contato:
            r.append((inicio, agora))
        elif perdido >= 0:
            r.append((inicio, perdido))
    return r


def somar(intervalos: list[tuple[int, int]], de: int, ate: int) -> int:
    return sum(max(0, min(ate, f) - max(de, i)) for i, f in intervalos)


def quedas(eventos: list[Evento], de: int, ate: int) -> int:
    return sum(e.tipo == QUEDA and de <= e.t < ate for e in eventos)


def reconstruir(linhas: list[tuple[int, int, int, int]], desde: int,
                existentes: list[Evento]) -> list[Evento]:
    """Quedas que aconteceram com o computador desligado, vistas no histórico do ESP32.

    ``linhas`` são (t, média, mínima, máxima) em ordem, uma a cada 5 minutos; ``desde`` é a
    última vez que o app leu ao vivo. O horário é aproximado e uma queda curta pode escapar.
    """
    novas: list[Evento] = []
    antes: list[int] = []  # as últimas médias: uma queda pode se dividir em duas delas
    fundo = anterior = 0
    caindo = False
    for t, med, _menor, _maior in linhas:
        if anterior and t - anterior > 1200:  # buraco no histórico: não dá para comparar
            antes, caindo = [], False
        anterior = t
        if not caindo:
            nivel = max(antes, default=med)
            if nivel - med >= 100:
                caindo, fundo, antes = True, med, []
                if t > desde:
                    novas.append(Evento(t, QUEDA, nivel))
            else:
                antes = [*antes, med][-3:]
        elif med - fundo >= 100:
            caindo, antes = False, [med]
            if t > desde:
                novas.append(Evento(t, VOLTOU, fundo))
        else:
            fundo = min(fundo, med)
    ja = [e for e in existentes if e.tipo in (QUEDA, VOLTOU)]
    return [n for n in novas if not any(e.tipo == n.tipo and abs(e.t - n.t) <= 600 for e in ja)]

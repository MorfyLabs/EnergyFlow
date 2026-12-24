"""Contas do gráfico: janela de tempo, agrupamento e marcas dos eixos (Eixo.java)."""

from __future__ import annotations

HORA, DIA = 3600, 86400
MENOR_JANELA = 300

_GRUPOS = (60, 120, 300, 600, 900, 1800, HORA, 2 * HORA, 3 * HORA, 6 * HORA, 12 * HORA, DIA,
           2 * DIA, 7 * DIA)
_MARCAS = (60, 120, 300, 600, 900, 1800, HORA, 2 * HORA, 3 * HORA, 6 * HORA, 12 * HORA, DIA,
           2 * DIA, 5 * DIA, 7 * DIA, 14 * DIA, 30 * DIA, 60 * DIA, 120 * DIA)
_VALORES = (0.02, 0.05, 0.1, 0.2, 0.25, 0.5, 1, 2, 5, 10, 20, 25, 50)


def ajustar(periodo: int, primeiro: int, agora: int) -> int:
    """Encolhe o período quando o histórico ainda é menor que ele."""
    if primeiro < 0:
        return periodo
    return min(periodo, max(MENOR_JANELA, agora - primeiro))


def momento(t: int, grupo: int, primeiro: int, agora: int) -> int:
    meio = t + grupo // 2
    if primeiro >= 0:
        meio = max(primeiro, meio)
    return min(agora, meio)


def grupo(janela: int, pontos: int) -> int:
    return next((g for g in _GRUPOS if janela // g <= pontos), _GRUPOS[-1])


def fracao(t: float, deslocamento: float, inicio: int, duracao: int) -> float:
    return (t - inicio + deslocamento) / duracao


def lacuna(g: int) -> int:
    return max(660, g * 2 + 60)


def limitar(inicio: int, duracao: int, primeiro: int, agora: int) -> tuple[int, int]:
    """(início, duração) sem passar do agora nem voltar antes dos dados."""
    if primeiro < 0:
        primeiro = agora
    maior = max(31 * DIA, agora - primeiro)
    duracao = max(MENOR_JANELA, min(maior, duracao))
    minimo = min(primeiro, agora - duracao)
    return max(minimo, min(agora - duracao, inicio)), duracao


def passo_tempo(janela: int, maximo: int) -> int:
    return next((p for p in _MARCAS if janela // p <= maximo), _MARCAS[-1])


def primeira_marca(inicio: int, passo: int, fuso: int) -> int:
    return (inicio + fuso + passo - 1) // passo * passo - fuso


def passo_valor(faixa: float, maximo: int) -> float:
    return next((p for p in _VALORES if faixa / p <= maximo), 100)

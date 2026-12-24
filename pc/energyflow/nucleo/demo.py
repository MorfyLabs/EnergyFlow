"""Dados emulados, para ver o app funcionando sem o ESP32 (Demo.java)."""

from __future__ import annotations

import random

from .banco import Banco
from .detector import CARREGANDO, DESCARREGANDO, INDEFINIDO, porcentagem
from .eixo import DIA, HORA
from .eventos import CHEIA, QUEDA, VOLTOU


def tensao(pct: int) -> float:
    """Tensão do pack que corresponde a uma porcentagem."""
    if pct >= 100:
        return 12.43
    baixo, alto = 9.9, 12.41
    for _ in range(24):
        meio = (baixo + alto) / 2
        if porcentagem(meio) < pct:
            baixo = meio
        else:
            alto = meio
    return alto


def leitura(segundos: float) -> tuple[int, float, int, bool]:
    """Volta de 60 s: carrega, fica cheia, acaba a energia, descarrega. (%, V, modo, cheia)."""
    v = int(segundos) % 60
    modo = INDEFINIDO
    if v < 22:
        pct, modo = 40 + v * 60 // 22, CARREGANDO
    elif v < 28:
        pct = 100
    else:
        pct, modo = 100 - (v - 28) * 92 // 31, DESCARREGANDO
    return pct, tensao(pct), modo, pct >= 100 and modo != DESCARREGANDO


def preencher(banco: Banco, agora: int) -> None:
    """Histórico de 35 dias com algumas quedas de energia."""
    banco.apagar_historico()
    banco.apagar_eventos()
    sorte = random.Random(7)
    quedas = []
    for dia in range(34, -1, -1):
        if dia not in (0, 1) and dia % 3:
            continue
        inicio = agora - dia * DIA - (3000 if dia == 0 else sorte.randrange(40000))
        quedas.append((inicio, inicio + (1500 if dia == 0 else 900 + sorte.randrange(3600))))
    quedas.insert(len(quedas) - 1, (agora - 11 * HORA, agora - 11 * HORA + 4200))
    t = (agora - 35 * DIA) // 60 * 60
    linhas = []
    while t < agora - 60:
        pct = 100.0
        for a, b in quedas:
            if a <= t < b:
                pct = 100 - (t - a) / 90
            elif b <= t < b + 5400:
                fim = 100 - (b - a) / 90
                pct = fim + (100 - fim) * (t - b) / 5400
        mv = round(tensao(int(pct)) * 1000) + sorte.randrange(13) - 6
        linhas.append((t, mv, mv - 8 - sorte.randrange(8), mv + 8 + sorte.randrange(8)))
        t += 60 if t > agora - DIA else 300
    banco.importar(linhas)
    for a, b in quedas:
        banco.evento(a, QUEDA, 12350)
        banco.evento(b, VOLTOU, round(tensao(int(100 - (b - a) / 90)) * 1000))
        if b + 5400 < agora:
            banco.evento(b + 5400, CHEIA, 12430)

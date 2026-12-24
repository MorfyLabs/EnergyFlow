"""Atualização pelo próprio programa, como no celular: lê um JSON publicado junto da versão,
baixa o instalador e confere o SHA-256 antes de abrir."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
from typing import NamedTuple
from urllib.error import HTTPError
from urllib.request import urlopen

ENDERECO = "https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/atualizacao-pc.json"
_PERMITIDO = "https://github.com/morfylabs/energyflow/releases/"


class Versao(NamedTuple):
    versao: str
    url: str
    sha256: str
    notas: str


def numeros(versao: str) -> tuple[int, ...]:
    return tuple(int(p) for p in versao.split("."))


def interpretar(corpo: str, atual: str) -> Versao | None:
    """A versão nova, ou None se esta já é a mais recente."""
    d = json.loads(corpo)
    nova = Versao(str(d["versao"]), str(d["url"]), str(d["sha256"]).lower(), str(d.get("notas", "")))
    if not nova.url.lower().startswith(_PERMITIDO) or len(nova.sha256) != 64:
        raise ValueError("arquivo de atualização inesperado")
    return nova if numeros(nova.versao) > numeros(atual) else None


def procurar(atual: str) -> Versao | None:
    try:
        with urlopen(ENDERECO, timeout=15) as r:
            return interpretar(r.read(100_000).decode("utf-8-sig"), atual)
    except HTTPError as erro:
        if erro.code == 404:  # a última publicação não traz o programa de computador
            return None
        raise


def baixar(nova: Versao, pasta: Path, progresso=lambda pct: None) -> Path:
    destino = pasta / "EnergyFlow-Setup.exe"
    conta = hashlib.sha256()
    with urlopen(nova.url, timeout=30) as r, open(destino, "wb") as saida:
        total, feito = int(r.headers.get("Content-Length") or 0), 0
        while bloco := r.read(1 << 18):
            saida.write(bloco)
            conta.update(bloco)
            feito += len(bloco)
            if total:
                progresso(feito * 100 // total)
    if conta.hexdigest() != nova.sha256:
        destino.unlink()
        raise ValueError("o arquivo baixado veio diferente do publicado")
    return destino

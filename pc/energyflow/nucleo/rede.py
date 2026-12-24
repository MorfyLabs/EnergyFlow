"""Acha o ESP32 na rede e conversa com ele, do mesmo jeito que o app do celular."""

from __future__ import annotations

import json
import socket
import time
from http.client import HTTPException
from urllib.request import ProxyHandler, build_opener

PORTA = 4210
PEDIDO, RESPOSTA = b"NOBREAK?", b"NOBREAK!"

# O ESP32 está na rede local: proxy do sistema não entra no caminho
_abrir = build_opener(ProxyHandler({})).open


def alvos(ip: str, broadcast: str | None) -> list[str]:
    """Para onde perguntar numa placa de rede: o broadcast e cada endereço do /24."""
    base = ip.rsplit(".", 1)[0] + "."
    lista = ["255.255.255.255"]
    if broadcast and broadcast not in lista:
        lista.append(broadcast)
    lista += [f"{base}{i}" for i in range(1, 255) if f"{base}{i}" != ip]
    return lista


def procurar(placas: list[tuple[str, str | None]], espera: float = 2.5,
             porta: int = PORTA) -> str | None:
    """IP do ESP32 ou None. ``placas`` = (ip do computador, broadcast) de cada placa ativa."""
    abertos = []
    try:
        for ip, broadcast in placas:
            try:
                s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
                s.setsockopt(socket.SOL_SOCKET, socket.SO_BROADCAST, 1)
                s.bind((ip, 0))
                s.setblocking(False)
            except OSError:
                continue
            abertos.append(s)
            for destino in alvos(ip, broadcast):
                try:
                    s.sendto(PEDIDO, (destino, porta))
                except OSError:
                    pass  # um endereço que falha não interrompe a busca
        fim = time.monotonic() + espera
        while abertos and time.monotonic() < fim:
            for s in abertos:
                try:
                    dados, origem = s.recvfrom(32)
                except OSError:  # nada ainda, ou o aviso de porta fechada do Windows
                    continue
                if dados == RESPOSTA:
                    return origem[0]
            time.sleep(0.05)
        return None
    finally:
        for s in abertos:
            s.close()


def baixar(url: str, espera: float = 2.5) -> str:
    with _abrir(url, timeout=espera) as r:
        return r.read(2_000_000).decode("utf-8")


def ler(ip: str) -> dict | None:
    try:
        dados = json.loads(baixar(f"http://{ip}/api"))
        float(dados["tensao"])
        return dados
    except (OSError, HTTPException, ValueError, KeyError, TypeError):
        return None


def interpretar_historico(corpo: str, agora: int) -> list[tuple[int, int, int, int]]:
    linhas = []
    for texto in corpo.split("\n"):
        partes = texto.strip().split(",")
        if len(partes) != 4:
            continue
        try:
            t, med, menor, maior = (int(p) for p in partes)
        except ValueError:
            continue
        if t <= agora + 3600:  # relógio errado fica de fora
            linhas.append((t, med, menor, maior))
    return linhas


def historico(ip: str, desde: int, agora: int) -> list[tuple[int, int, int, int]]:
    """Tudo o que o ESP32 guardou depois de ``desde``, em partes de 500."""
    tudo: list[tuple[int, int, int, int]] = []
    for _ in range(60):
        parte = interpretar_historico(
            baixar(f"http://{ip}/historico?desde={desde}&agora={agora}", 8), agora)
        tudo += parte
        novo = max((linha[0] for linha in parte), default=desde)
        if novo <= desde or len(parte) < 500:
            break
        desde = novo
    return tudo

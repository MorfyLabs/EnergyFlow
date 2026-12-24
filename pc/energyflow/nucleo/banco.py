"""Histórico no computador: uma linha por minuto (ou 5 min, vinda do ESP32)."""

from __future__ import annotations

import sqlite3
import threading
import time
from typing import NamedTuple, TextIO

from .detector import porcentagem
from .eventos import Evento
from .eixo import DIA


class Ponto(NamedTuple):
    t: int
    med: int  # milivolts
    min: int
    max: int


class Banco:
    def __init__(self, caminho: str) -> None:
        self._db = sqlite3.connect(caminho, check_same_thread=False)
        self._trava = threading.RLock()
        with self._trava, self._db:
            self._db.execute("CREATE TABLE IF NOT EXISTS amostras(t INTEGER PRIMARY KEY,"
                             " med INTEGER NOT NULL, min INTEGER NOT NULL, max INTEGER NOT NULL)")
            self._db.execute("CREATE TABLE IF NOT EXISTS eventos(id INTEGER PRIMARY KEY"
                             " AUTOINCREMENT, t INTEGER NOT NULL, tipo INTEGER NOT NULL,"
                             " mv INTEGER NOT NULL)")

    def _ler(self, sql: str, args: tuple = ()) -> list[tuple]:
        with self._trava:
            return self._db.execute(sql, args).fetchall()

    def _mudar(self, sql: str, args: tuple = ()) -> None:
        with self._trava, self._db:
            self._db.execute(sql, args)

    def fechar(self) -> None:
        with self._trava:
            self._db.close()

    def gravar(self, t: int, med: int, menor: int, maior: int) -> None:
        self._mudar("INSERT OR REPLACE INTO amostras VALUES(?,?,?,?)", (t, med, menor, maior))

    def importar(self, linhas: list[tuple[int, int, int, int]]) -> int:
        """Linhas do ESP32; o que o computador já mediu não é sobrescrito."""
        with self._trava, self._db:
            antes = self._db.total_changes
            self._db.executemany("INSERT OR IGNORE INTO amostras VALUES(?,?,?,?)", linhas)
            return self._db.total_changes - antes

    def evento(self, t: int, tipo: int, mv: int) -> None:
        self._mudar("INSERT INTO eventos(t,tipo,mv) VALUES(?,?,?)", (t, tipo, mv))

    def agrupado(self, de: int, ate: int, grupo: int, fuso: int) -> list[Ponto]:
        """Média, mínima e máxima por grupo de segundos, alinhado ao relógio local."""
        linhas = self._ler(
            "SELECT ((t+?)/?)*?-?, AVG(med), MIN(min), MAX(max) FROM amostras"
            " WHERE t>=? AND t<? GROUP BY (t+?)/? ORDER BY 1",
            (fuso, grupo, grupo, fuso, de, ate, fuso, grupo))
        return [Ponto(t, int(med + 0.5), a, b) for t, med, a, b in linhas]

    def amostras(self, de: int = 0) -> list[Ponto]:
        return [Ponto(*r) for r in self._ler("SELECT * FROM amostras WHERE t>=? ORDER BY t", (de,))]

    def primeiro(self, de: int = 0) -> int:
        r = self._ler("SELECT MIN(t) FROM amostras WHERE t>=?", (de,))[0][0]
        return -1 if r is None else r

    def quantidade(self) -> int:
        return self._ler("SELECT COUNT(*) FROM amostras")[0][0]

    def eventos_desde(self, de: int) -> list[Evento]:
        return [Evento(*r) for r in self._ler(
            "SELECT t,tipo,mv FROM eventos WHERE t>=? ORDER BY t,id", (de,))]

    def ultimos_eventos(self, quantos: int) -> list[Evento]:
        r = self._ler("SELECT t,tipo,mv FROM eventos ORDER BY t DESC,id DESC LIMIT ?", (quantos,))
        return [Evento(*x) for x in reversed(r)]

    def exportar(self, saida: TextIO) -> None:
        saida.write("data_hora;tensao_media;tensao_min;tensao_max;carga_percentual\n")
        for p in self.amostras():
            def br(mv: int) -> str:
                return f"{mv / 1000:.2f}".replace(".", ",")
            saida.write(f"{time.strftime('%d/%m/%Y %H:%M', time.localtime(p.t))};{br(p.med)};"
                        f"{br(p.min)};{br(p.max)};{porcentagem(p.med / 1000)}\n")

    def apagar_eventos(self) -> None:
        self._mudar("DELETE FROM eventos")

    def apagar_historico(self) -> None:
        self._mudar("DELETE FROM amostras")

    def limpar_antigos(self) -> None:
        corte = int(time.time()) - 400 * DIA
        self._mudar("DELETE FROM amostras WHERE t<?", (corte,))
        self._mudar("DELETE FROM eventos WHERE t<?", (corte,))

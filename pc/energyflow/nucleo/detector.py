"""Decide pela tensão se está carregando ou descarregando (mesma conta do Detector.java).

Só muda de estado com uma variação que se mantém: picos e oscilações curtas são ignorados.
"""

from __future__ import annotations

DESCARREGANDO, INDEFINIDO, CARREGANDO = -1, 0, 1
_BLOCOS = 10  # tendência lenta: 10 blocos de 1 minuto
_CURVA_V = (3.30, 3.50, 3.60, 3.70, 3.80, 3.90, 4.00, 4.10, 12.41 / 3)
_CURVA_P = (0, 6, 12, 25, 45, 65, 80, 90, 100)


def porcentagem(pack: float) -> int:
    """Curva Li-ion 3S; 12,41 V no pack = 100%."""
    c = pack / 3
    if c <= _CURVA_V[0]:
        return 0
    for i in range(1, len(_CURVA_V)):
        if c <= _CURVA_V[i]:
            v0, v1, p0, p1 = _CURVA_V[i - 1], _CURVA_V[i], _CURVA_P[i - 1], _CURVA_P[i]
            return int(p0 + (p1 - p0) * (c - v0) / (v1 - v0) + 0.5)
    return 100


def _mediana(v: list[int]) -> int:
    return sorted(v)[len(v) // 2] if v else 0


class Detector:
    def __init__(self) -> None:
        self.limpar()

    def limpar(self) -> None:
        self._leituras: list[tuple[int, int]] = []  # (hora em ms, milivolts)
        self.modo = INDEFINIDO
        self.cheia = False
        self._base = 0

    def adicionar(self, agora: int, volts: float) -> None:
        # Depois de um minuto sem leitura, começa de novo
        if self._leituras and agora - self._leituras[-1][0] > 60000:
            self.limpar()
        self._leituras.append((agora, int(volts * 1000 + 0.5)))
        while agora - self._leituras[0][0] > _BLOCOS * 60000:
            self._leituras.pop(0)

        recente = self._janela(agora, -1, 60000)
        antes = self._janela(agora, 60000, 180000)
        degrau = False
        if len(recente) >= 20 and len(antes) >= 40:
            a, r = _mediana(antes), _mediana(recente)
            # Exige que quase todo o último minuto esteja acima (ou abaixo)
            if r - a > 100 and _fracao_acima(recente, a + 70) >= 0.9:
                self.modo, self._base, degrau = CARREGANDO, a, True
            elif a - r > 100 and 1 - _fracao_acima(recente, a - 70) >= 0.9:
                self.modo, self._base, degrau = DESCARREGANDO, a, True
        if not degrau:
            self._tendencia_lenta(agora)
            # A tensão voltou ao ponto de partida: não era mudança de verdade
            if len(recente) >= 20:
                r = _mediana(recente)
                if self.modo == CARREGANDO and r < self._base + 40:
                    self.modo = INDEFINIDO
                if self.modo == DESCARREGANDO and r > self._base - 40:
                    self.modo = INDEFINIDO
        curta = _mediana(self._janela(agora, -1, 30000))
        if self.modo == DESCARREGANDO or curta < 12300:
            self.cheia = False
        elif curta >= 12410 and len(recente) >= 20:
            self.cheia = True

    def _tendencia_lenta(self, agora: int) -> None:
        m = [0] * _BLOCOS
        for i in range(_BLOCOS):
            bloco = self._janela(agora, -1 if i == 0 else i * 60000, (i + 1) * 60000)
            if len(bloco) < 10:
                return
            m[_BLOCOS - 1 - i] = _mediana(bloco)
        sobe = all(m[i] >= m[i - 1] - 10 for i in range(1, _BLOCOS))
        desce = all(m[i] <= m[i - 1] + 10 for i in range(1, _BLOCOS))
        dif = int((m[-1] + m[-2] + m[-3] - m[0] - m[1] - m[2]) / 3)
        if self.modo == CARREGANDO and dif < 10:
            self.modo = INDEFINIDO
        meio = int((m[4] + m[5] + m[6]) / 3) - int((m[0] + m[1] + m[2]) / 3)
        gradual = (dif != 0 and (meio > 0) - (meio < 0) == (dif > 0) - (dif < 0)
                   and abs(dif) // 4 <= abs(meio) <= abs(dif) * 3 // 4)
        if gradual and sobe and dif >= 35 and m[-1] - m[0] >= 50:
            self.modo, self._base = CARREGANDO, m[0]
        elif gradual and desce and dif <= -35 and m[0] - m[-1] >= 50:
            self.modo, self._base = DESCARREGANDO, m[0]

    def _janela(self, agora: int, de: int, ate: int) -> list[int]:
        """Leituras com idade maior que ``de`` e até ``ate`` milissegundos."""
        return [mv for t, mv in self._leituras if de < agora - t <= ate]


def _fracao_acima(v: list[int], limite: int) -> float:
    return sum(x > limite for x in v) / len(v)

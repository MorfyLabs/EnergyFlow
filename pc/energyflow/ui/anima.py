"""Animações no ritmo do monitor: o mais fluido possível, parando quando ninguém vê."""

from __future__ import annotations

import math

from PySide6.QtCore import QEasingCurve, Qt, QTimer, QVariantAnimation
from PySide6.QtGui import QGuiApplication


def quadro_ms() -> int:
    """Intervalo de um quadro na tela principal (60 a 240 Hz)."""
    tela = QGuiApplication.primaryScreen()
    hz = tela.refreshRate() if tela else 60
    return max(4, int(1000 / min(240.0, max(60.0, hz or 60))))


def relogio(dono, ao_bater) -> QTimer:
    t = QTimer(dono)
    t.setTimerType(Qt.TimerType.PreciseTimer)  # o relógio comum do Windows pula quadros
    t.timeout.connect(ao_bater)
    return t


def animar(dono, de: float, ate: float, ms: int, ao_mudar, ao_fim=None) -> QVariantAnimation:
    a = QVariantAnimation(dono)
    a.setStartValue(float(de))
    a.setEndValue(float(ate))
    a.setDuration(ms)
    a.setEasingCurve(QEasingCurve.Type.OutCubic)
    a.valueChanged.connect(ao_mudar)
    if ao_fim:
        a.finished.connect(ao_fim)
    a.start(QVariantAnimation.DeletionPolicy.DeleteWhenStopped)
    return a


def intervalo(custo_ms: float) -> int:
    """Um quadro a cada um, dois... quadros do monitor, conforme o peso do desenho:
    regular e com folga para o outro desenho e o resto da tela."""
    quadro = quadro_ms()
    return quadro * max(1, math.ceil(custo_ms * 1.8 / quadro))

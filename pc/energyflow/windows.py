"""O que só o Windows faz. Fora dele as funções não fazem nada."""

from __future__ import annotations

import sys

from .nucleo.passeio import AREA_DE_TRABALHO, Janela

WINDOWS = sys.platform == "win32"
_CHAVE = r"Software\Microsoft\Windows\CurrentVersion\Run"
_NOME = "EnergyFlow"

if WINDOWS:
    import ctypes
    import os
    import winreg
    from ctypes import wintypes as w

    _u = ctypes.WinDLL("user32", use_last_error=True)
    _shell = ctypes.WinDLL("shell32")

    class _Monitor(ctypes.Structure):
        _fields_ = [("tamanho", w.DWORD), ("monitor", w.RECT), ("trabalho", w.RECT), ("opcoes", w.DWORD)]

    def _fn(nome, resultado, *args):
        f = getattr(_u, nome)
        f.restype, f.argtypes = resultado, args
        return f

    _frente = _fn("GetForegroundWindow", w.HWND)
    _retangulo = _fn("GetWindowRect", w.BOOL, w.HWND, ctypes.POINTER(w.RECT))
    _classe = _fn("GetClassNameW", ctypes.c_int, w.HWND, w.LPWSTR, ctypes.c_int)
    _monitor = _fn("MonitorFromWindow", w.HANDLE, w.HWND, w.DWORD)
    _info = _fn("GetMonitorInfoW", w.BOOL, w.HANDLE, ctypes.POINTER(_Monitor))
    _visivel = _fn("IsWindowVisible", w.BOOL, w.HWND)
    _minimizada = _fn("IsIconic", w.BOOL, w.HWND)
    _estilo = _fn("GetWindowLongW", ctypes.c_long, w.HWND, ctypes.c_int)
    _processo = _fn("GetWindowThreadProcessId", w.DWORD, w.HWND, ctypes.POINTER(w.DWORD))
    _posicionar = _fn("SetWindowPos", w.BOOL, w.HWND, w.HWND, ctypes.c_int, ctypes.c_int,
                      ctypes.c_int, ctypes.c_int, w.UINT)


def _monitor_de(hwnd) -> tuple[tuple[int, int], object]:
    info = _Monitor()
    info.tamanho = ctypes.sizeof(info)
    _info(_monitor(hwnd, 2), ctypes.byref(info))  # o mais próximo
    return (info.monitor.left, info.monitor.top), info.monitor


def olhar(hwnd) -> Janela | None:
    """Como está uma janela; None se ela não existe mais ou é do próprio EnergyFlow."""
    if not WINDOWS or not hwnd:
        return None
    r, pid = w.RECT(), w.DWORD()
    if not _retangulo(hwnd, ctypes.byref(r)):
        return None
    _processo(hwnd, ctypes.byref(pid))
    if pid.value == os.getpid():
        return None
    nome = ctypes.create_unicode_buffer(128)
    _classe(hwnd, nome, 128)
    canto, m = _monitor_de(hwnd)
    # janela com barra de título é só uma janela maximizada, mesmo cobrindo tudo
    com_titulo = (_estilo(hwnd, -16) & 0x00C00000) == 0x00C00000
    cobre = (not com_titulo and r.left <= m.left and r.top <= m.top
             and r.right >= m.right and r.bottom >= m.bottom)
    return Janela(canto, cobre, nome.value, bool(_visivel(hwnd)) and not _minimizada(hwnd))


def em_foco() -> tuple[int, Janela | None, bool]:
    """(identificador, janela em foco, jogo Direct3D em tela cheia exclusiva)."""
    if not WINDOWS:
        return 0, None, False
    estado = ctypes.c_int()
    d3d = _shell.SHQueryUserNotificationState(ctypes.byref(estado)) == 0 and estado.value == 3
    hwnd = _frente()
    return hwnd or 0, olhar(hwnd), d3d


def monitor_de(hwnd: int) -> tuple[int, int]:
    return _monitor_de(hwnd)[0] if WINDOWS else (0, 0)


def area_de_trabalho_em_foco() -> bool:
    """Você está na área de trabalho (inclusive depois de Win+D)."""
    if not WINDOWS:
        return False
    nome = ctypes.create_unicode_buffer(128)
    _classe(_frente(), nome, 128)
    return nome.value in AREA_DE_TRABALHO


def empilhar(hwnd: int, na_frente: bool) -> None:
    """Coloca a janela na frente de tudo ou atrás dos programas, sem roubar o foco."""
    if not WINDOWS:
        return
    sem_mexer = 0x0001 | 0x0002 | 0x0010  # tamanho, posição e foco
    if na_frente:
        _posicionar(hwnd, w.HWND(-1), 0, 0, 0, 0, sem_mexer)
    else:
        _posicionar(hwnd, w.HWND(-2), 0, 0, 0, 0, sem_mexer)  # deixa de ser "sempre no topo"
        _posicionar(hwnd, w.HWND(1), 0, 0, 0, 0, sem_mexer)  # vai para o fundo


def relogio_fino() -> None:
    """Passo de 1 ms: o normal do Windows (15,6 ms) deixa a animação irregular."""
    if WINDOWS:
        ctypes.WinDLL("winmm").timeBeginPeriod(1)


def inicia_com_o_windows() -> bool:
    if not WINDOWS:
        return False
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, _CHAVE) as chave:
            winreg.QueryValueEx(chave, _NOME)
        return True
    except OSError:
        return False


def iniciar_com_o_windows(ligado: bool) -> None:
    if not WINDOWS:
        return
    comando = f'"{sys.executable}" --bandeja'
    if not getattr(sys, "frozen", False):
        comando = f'"{sys.executable}" -m energyflow --bandeja'
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, _CHAVE) as chave:
        if ligado:
            winreg.SetValueEx(chave, _NOME, 0, winreg.REG_SZ, comando)
        else:
            try:
                winreg.DeleteValue(chave, _NOME)
            except OSError:
                pass

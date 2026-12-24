import os
import time

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6.QtWidgets import QApplication  # noqa: E402

from energyflow.ui import mascote, tema  # noqa: E402
from energyflow.ui.app import Programa  # noqa: E402


def test_abre_todas_as_telas_e_o_mascote_solto(tmp_path):
    app = QApplication.instance() or QApplication([])
    tema.carregar_fontes()
    erros = []
    import sys
    antes, sys.excepthook = sys.excepthook, lambda *e: erros.append(e)
    try:
        p = Programa(app, tmp_path, com_rede=False)
        p.mostrar()
        p.demonstracao(True)
        for aba in range(4):
            p.janela.ir(aba)
            p.janela.grab()
        for tema_escolhido in (0, 1, 2):
            p.prefs["tema"] = tema_escolhido
            p.mudou("tema")
        p.prefs["pet"] = True
        p.mudou("pet")
        p.pet.tique()
        p.pet.menu()
        p.notificar("Teste", "Aviso")
        for _ in range(5):
            app.processEvents()
            time.sleep(0.02)
        for modelo in range(len(mascote.MODELOS)):
            m = mascote.Mascote(modelo)
            for humor, fluxo in ((mascote.FELIZ, 0), (mascote.CARREGANDO, 1), (mascote.PREOCUPADO, -1),
                                 (mascote.DORMINDO, 0)):
                m.definir(60, True, humor, 20, fluxo)
                m.andando = 1
                from PySide6.QtGui import QImage, QPainter
                imagem = QImage(300, 300, QImage.Format.Format_ARGB32)
                pintor = QPainter(imagem)
                m.pintar(pintor, 300, 300, 1.0 + fluxo)
                pintor.end()
        p.demonstracao(False)
        p.sair()
    finally:
        sys.excepthook = antes
    assert not erros
    assert (tmp_path / "config.json").exists()

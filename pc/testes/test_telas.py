import os
import time

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6.QtWidgets import QApplication  # noqa: E402

from energyflow.ui import mascote, tema  # noqa: E402
from energyflow.ui.app import Programa  # noqa: E402

APP = QApplication.instance() or QApplication([])  # uma só, viva até o fim dos testes


def test_abre_todas_as_telas_e_o_mascote_solto(tmp_path):
    app = APP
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


def test_mudar_o_tamanho_nao_move_o_mascote(tmp_path):
    app = APP
    p = Programa(app, tmp_path, com_rede=False)
    p.prefs["pet"] = True
    p.mudou("pet")
    p.pet.passeio.mover(300, 300)
    janela_antes = p.janela.paginas
    p.pet._trocar("pet_raio", 40)
    assert (p.pet.passeio.x, p.pet.passeio.y) == (300, 300)
    assert p.janela.paginas is janela_antes  # a tela não foi recriada
    assert p.janela.ajustes.barra_tamanho.value() == 40
    p.mostrar()
    for aba in (1, 2, 1, 0):  # trocar rápido de tela não pode quebrar a transição
        p.janela.ir(aba)
        app.processEvents()
    p.sair()


def test_relatorio_em_pdf_e_especiais(tmp_path):
    from PySide6.QtGui import QImage, QPainter

    from energyflow.ui import relatorio

    tema.carregar_fontes()
    p = Programa(APP, tmp_path, com_rede=False)
    p.demonstracao(True)
    destino = tmp_path / "r.pdf"
    relatorio.gerar(str(destino), p.estado)
    assert destino.read_bytes().startswith(b"%PDF") and destino.stat().st_size > 5000
    p.demonstracao(False)
    p.sair()
    imagem = QImage(260, 260, QImage.Format.Format_ARGB32)
    for modelo in range(len(mascote.MODELOS)):
        m = mascote.Mascote(modelo)
        m.definir(60, True, mascote.FELIZ, 20, 0)
        m.cutucar()
        for passo in range(30):
            pintor = QPainter(imagem)
            m.pintar(pintor, 260, 260, passo * 0.1)
            pintor.end()
        assert m.especial is None  # o efeito termina sozinho

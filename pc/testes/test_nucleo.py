import json
import random
import socket
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from energyflow.nucleo import detector, eventos, rede
from energyflow.nucleo.banco import Banco
from energyflow.nucleo.estado import PADRAO, Estado
from energyflow.nucleo.passeio import Area, Janela, Passeio, tela_cheia

TELA = [Area(0, 0, 1920, 1040)]
DUAS = TELA + [Area(-1280, 0, 1280, 984)]


def test_porcentagem():
    assert detector.porcentagem(9.0) == 0
    assert detector.porcentagem(12.45) == 100
    assert detector.porcentagem(11.4) == 45


def test_detector_queda_e_volta():
    d = detector.Detector()
    t = 0
    for volts, quantos in ((12.4, 90), (11.9, 60)):
        for _ in range(quantos):
            d.adicionar(t, volts)
            t += 2000
    assert d.modo == detector.DESCARREGANDO
    for _ in range(60):
        d.adicionar(t, 12.42)
        t += 2000
    assert d.modo != detector.DESCARREGANDO


def test_queda_com_computador_desligado():
    linhas = [(t, mv, mv, mv) for t, mv in zip(range(1000, 4000, 300),
              (12400, 12400, 11900, 11800, 11750, 12100, 12300, 12400, 12400, 12400))]
    novas = eventos.reconstruir(linhas, 1000, [])
    assert [(e.tipo, e.t) for e in novas] == [(eventos.QUEDA, 1600), (eventos.VOLTOU, 2500)]
    assert eventos.reconstruir(linhas, 1000, novas) == []


def test_reconstroi_depois_da_primeira_leitura(tmp_path):
    agora = [100_000]
    prefs = dict(PADRAO, ip="1.2.3.4", vistoEm=90_000)
    e = Estado(Banco(str(tmp_path / "b.db")), prefs, agora=lambda: agora[0], relogio=lambda: agora[0])
    e.aplicar({"tensao": 12.4})
    linhas = [(t, mv, mv, mv) for t, mv in ((90_300, 12400), (90_600, 11800), (90_900, 12300))]
    e.importar(linhas)
    assert [x.tipo for x in e.banco.eventos_desde(0)] == [eventos.QUEDA, eventos.VOLTOU]


def test_passeio_anda_fica_dentro_e_pode_ser_colocado():
    p = Passeio(500, 500, 80, 80, random.Random(1))
    andou = False
    for _ in range(6000):
        andou |= p.passo(1 / 60, DUAS)
        assert -1280 + 80 <= p.x <= 1920 - 80 and 80 <= p.y <= 1040 - 80
    assert andou
    p.pegar()
    p.mover(5000, -300)
    assert not p.passo(1 / 60, TELA)
    p.soltar(TELA)
    assert (p.x, p.y) == (1840, 80)
    assert not p.passo(1.0, TELA)  # fica um pouco onde foi colocado


def test_passeio_parado_e_seguindo():
    p = Passeio(500, 500, 80, 80)
    p.parado = True
    assert not any(p.passo(1, TELA) for _ in range(30))
    p.parado, p.seguindo = False, True
    for _ in range(600):
        p.passo(1 / 60, TELA, mouse=(1500, 500))
    assert 1350 < p.x < 1500


def test_tela_cheia():
    jogo = Janela((0, 0), True, "UnrealWindow")
    programa = Janela((0, 0), False, "Chrome")
    outro = Janela((-1280, 0), False, "Chrome")
    assert tela_cheia(jogo, False, {}) == {(0, 0)}
    assert tela_cheia(outro, False, {1: jogo}) == {(0, 0)}  # clicou no outro monitor
    assert tela_cheia(programa, False, {1: jogo}) == set()
    assert tela_cheia(Janela((0, 0), True, "WorkerW"), False, {}) == set()


def test_acha_e_le_um_esp32_de_mentira():
    udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    udp.bind(("127.0.0.1", 0))

    def responder():
        dados, origem = udp.recvfrom(32)
        if dados == rede.PEDIDO:
            udp.sendto(rede.RESPOSTA, origem)

    threading.Thread(target=responder, daemon=True).start()
    # a placa de teste é outro endereço da mesma rede local do computador
    assert rede.procurar([("127.0.0.2", None)], porta=udp.getsockname()[1]) == "127.0.0.1"
    udp.close()

    class Esp(BaseHTTPRequestHandler):
        def do_GET(self):
            corpo = (json.dumps({"tensao": 12.1}) if self.path == "/api"
                     else "1000,12000,11900,12100\nlixo\n").encode()
            self.send_response(200)
            self.end_headers()
            self.wfile.write(corpo)

        def log_message(self, *args):
            pass

    http = ThreadingHTTPServer(("127.0.0.1", 0), Esp)
    threading.Thread(target=http.serve_forever, daemon=True).start()
    ip = f"127.0.0.1:{http.server_address[1]}"
    assert rede.ler(ip) == {"tensao": 12.1}
    assert rede.historico(ip, 0, 5000) == [(1000, 12000, 11900, 12100)]
    http.shutdown()


def test_atualizacao():
    from energyflow.nucleo import atualiza
    corpo = json.dumps({"versao": "1.1.0", "sha256": "a" * 64,
                        "url": "https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/x.exe"})
    assert atualiza.interpretar(corpo, "1.0.0").versao == "1.1.0"
    assert atualiza.interpretar(corpo, "1.1.0") is None
    try:
        atualiza.interpretar(corpo.replace("github.com/MorfyLabs", "exemplo.com"), "1.0.0")
    except ValueError:
        pass
    else:
        raise AssertionError("aceitou endereço de fora")


def test_queda_dividida_em_duas_medias():
    linhas = [(t, mv, mv, mv) for t, mv in zip(range(0, 1800, 300), (12400, 12400, 12340, 12280, 12270, 12260))]
    assert [(e.tipo, e.t) for e in eventos.reconstruir(linhas, 0, [])] == [(eventos.QUEDA, 900)]


def test_acordar_o_computador_nao_vira_alarme(tmp_path):
    agora, avisos = [1000.0], []
    e = Estado(Banco(str(tmp_path / "b.db")), dict(PADRAO, ip="1.2.3.4"), avisos.append,
               agora=lambda: agora[0], relogio=lambda: agora[0])
    e.aplicar({"tensao": 12.4})
    agora[0] += 3600  # suspenso por uma hora
    e.aplicar(None)
    assert eventos.SEM_SINAL not in avisos
    for _ in range(60):
        agora[0] += 2
        e.aplicar(None)
    assert avisos.count(eventos.SEM_SINAL) == 1


def test_resposta_cortada_nao_derruba():
    servidor = socket.socket()
    servidor.bind(("127.0.0.1", 0))
    servidor.listen()

    def cortar():
        for resposta in (b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\n{\"ten", b"lixo\r\n\r\n"):
            c, _ = servidor.accept()
            c.recv(1000)
            c.sendall(resposta)
            c.close()

    threading.Thread(target=cortar, daemon=True).start()
    ip = f"127.0.0.1:{servidor.getsockname()[1]}"
    assert rede.ler(ip) is None
    assert rede.ler(ip) is None
    servidor.close()

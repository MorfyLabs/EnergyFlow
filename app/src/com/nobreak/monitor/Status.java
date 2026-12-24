package com.nobreak.monitor;

/** Textos e cores do estado estimado pelo Detector. */
final class Status {
    static final int DESCARREGANDO = Detector.DESCARREGANDO, INDEFINIDO = Detector.INDEFINIDO,
            CARREGANDO = Detector.CARREGANDO;
    private static final Detector detector = new Detector();
    static int modo = INDEFINIDO;

    private static boolean demonstrando, cheiaDemo;

    static void demonstrar(int modoDemo, boolean estaCheia) {
        demonstrando = true;
        modo = modoDemo;
        cheiaDemo = estaCheia;
    }

    static void reiniciar() {
        demonstrando = false;
        detector.limpar();
        modo = INDEFINIDO;
    }

    static void atualizar() {
        detector.adicionar(Nucleo.ultimaResposta, Nucleo.volts);
        modo = detector.modo;
    }

    static boolean cheia() {
        return demonstrando ? cheiaDemo : detector.cheia;
    }

    static String nome() {
        int limite = Nucleo.prefs.getInt("limite", 20);
        if (cheia()) return "Carregada";
        if (modo == CARREGANDO) return "Carregando";
        if (Nucleo.porcento <= 5) return "Bateria cr\u00edtica";
        if (Nucleo.porcento <= limite) return "Bateria baixa";
        if (modo == DESCARREGANDO) return "Na bateria";
        return "Est\u00e1vel";
    }

    static String explicacao() {
        if (cheia()) return "Carga completa (estimativa)";
        if (modo == CARREGANDO) return "A tens\u00e3o subiu e se manteve: provavelmente na tomada";
        if (modo == DESCARREGANDO) return "A tens\u00e3o caiu e se manteve: poss\u00edvel falta de energia";
        return "Sem carga nem consumo percept\u00edvel";
    }

    static int cor() {
        if (cheia()) return Ui.VERDE;
        if (modo == CARREGANDO) return Ui.AZUL;
        if (Nucleo.porcento <= Nucleo.prefs.getInt("limite", 20)) return Ui.VERMELHO;
        if (modo == DESCARREGANDO) return Ui.AMARELO;
        return Ui.BRANCO;
    }
}

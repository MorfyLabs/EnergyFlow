package com.nobreak.monitor;

/** Textos e cores do estado estimado pelo Detector. */
final class Status {
    static final int DESCARREGANDO = Detector.DESCARREGANDO, INDEFINIDO = Detector.INDEFINIDO,
            CARREGANDO = Detector.CARREGANDO;
    private static final Detector detector = new Detector();
    static int modo = INDEFINIDO;

    static void atualizar() {
        detector.adicionar(Nucleo.ultimaResposta, Nucleo.volts);
        modo = detector.modo;
    }

    static boolean cheia() {
        return detector.cheia;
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
        if (cheia()) return 0xFF00E5A8;
        if (modo == CARREGANDO) return 0xFF00B8FF;
        if (Nucleo.porcento <= Nucleo.prefs.getInt("limite", 20)) return 0xFFFF5C7A;
        if (modo == DESCARREGANDO) return 0xFFFFC14D;
        return 0xFFFFFFFF;
    }
}

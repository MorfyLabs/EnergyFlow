package com.nobreak.monitor;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;

/** Dados de mentira para ver o app funcionando sem o ESP32. */
final class Demo {
    static final int AUTOMATICO = 0, CARREGANDO = 1, CARREGADA = 2, NA_BATERIA = 3, BAIXA = 4,
            ESTAVEL = 5, SEM_CONEXAO = 6;
    static final String[] NOMES = {"Autom\u00e1tico", "Carregando", "Carregada", "Na bateria",
            "Bateria baixa", "Est\u00e1vel", "Sem sinal"};
    private static final int[] PADRAO = {0, 63, 100, 72, 12, 84, 0};

    static final class Leitura {
        boolean conectado, cheia;
        int porcento, modo;
        float volts;
        long uptime;
    }

    static int cenario = AUTOMATICO;
    static int porcento = 63;
    private static long comeco = -1;
    private static boolean descarregando;

    static void reiniciar() {
        cenario = AUTOMATICO;
        porcento = 63;
        comeco = -1;
    }

    static void escolher(int qual) {
        cenario = qual;
        porcento = PADRAO[qual];
        comeco = -1;
    }

    static boolean naBateria() {
        return descarregando;
    }

    /** Tensao do pack que corresponde a uma porcentagem (curva do Detector ao contrario). */
    static float tensao(int pct) {
        float baixo = 9.9f, alto = 12.41f;
        if (pct >= 100) return 12.43f;
        for (int i = 0; i < 24; i++) {
            float meio = (baixo + alto) / 2;
            if (Detector.porcentagem(meio) < pct) baixo = meio;
            else alto = meio;
        }
        return alto;
    }

    static Leitura ler(long relogio) {
        if (comeco < 0) comeco = relogio;
        long s = (relogio - comeco) / 1000;
        int modo = Detector.INDEFINIDO;
        int pct = porcento;
        if (cenario == AUTOMATICO) {
            // volta de 60 s: carrega, fica cheia, acaba a energia, descarrega, volta
            long v = s % 60;
            if (v < 22) {
                pct = 40 + (int) (v * 60 / 22);
                modo = Detector.CARREGANDO;
            } else if (v < 28) {
                pct = 100;
            } else {
                pct = 100 - (int) ((v - 28) * 92 / 31);
                modo = Detector.DESCARREGANDO;
            }
            porcento = pct;
        } else if (cenario == CARREGANDO) {
            modo = Detector.CARREGANDO;
        } else if (cenario == NA_BATERIA || cenario == BAIXA) {
            modo = Detector.DESCARREGANDO;
        }
        Leitura r = new Leitura();
        r.conectado = cenario != SEM_CONEXAO;
        r.porcento = r.conectado ? pct : 0;
        r.modo = r.conectado ? modo : Detector.INDEFINIDO;
        r.cheia = r.conectado && pct >= 100 && modo != Detector.DESCARREGANDO;
        r.volts = tensao(pct);
        r.uptime = 3 * 86400 + 5 * 3600 + 17 * 60 + s;
        descarregando = r.conectado && modo == Detector.DESCARREGANDO;
        return r;
    }

    /** Recria um historico de 35 dias com algumas quedas de energia. */
    static void preencher(Banco banco, long agora) {
        banco.apagarHistorico();
        banco.apagarEventos();
        Random sorte = new Random(7);
        List<long[]> linhas = new ArrayList<>();
        List<long[]> quedas = new ArrayList<>(); // {inicio, fim}
        for (int dia = 34; dia >= 0; dia--) {
            if (dia != 0 && dia != 1 && dia % 3 != 0) continue;
            // a de hoje e recente, para aparecer no grafico da ultima hora
            long inicio = agora - dia * Eixo.DIA - (dia == 0 ? 3000 : sorte.nextInt(40000));
            quedas.add(new long[]{inicio, inicio + (dia == 0 ? 1500 : 900 + sorte.nextInt(3600))});
        }
        // mais uma queda hoje cedo, para o grafico de 24 h ter o que mostrar
        quedas.add(quedas.size() - 1, new long[]{agora - 11 * Eixo.HORA, agora - 11 * Eixo.HORA + 4200});
        long t = agora - 35 * Eixo.DIA;
        t -= t % 60;
        while (t < agora - 60) {
            float pct = 100;
            for (long[] q : quedas) {
                if (t >= q[0] && t < q[1]) pct = 100 - (t - q[0]) / 90f;
                else if (t >= q[1] && t < q[1] + 5400) {
                    float fim = 100 - (q[1] - q[0]) / 90f;
                    pct = fim + (100 - fim) * (t - q[1]) / 5400f;
                }
            }
            int mv = Math.round(tensao((int) pct) * 1000) + sorte.nextInt(13) - 6;
            linhas.add(new long[]{t, mv, mv - 8 - sorte.nextInt(8), mv + 8 + sorte.nextInt(8)});
            t += t > agora - Eixo.DIA ? 60 : 300;
        }
        banco.importar(linhas);
        for (long[] q : quedas) {
            banco.evento(q[0], Evento.QUEDA, 12350);
            banco.evento(q[1], Evento.VOLTOU, Math.round(tensao((int) (100 - (q[1] - q[0]) / 90)) * 1000));
            if (q[1] + 5400 < agora) banco.evento(q[1] + 5400, Evento.CHEIA, 12430);
        }
    }
}

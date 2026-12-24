package com.nobreak.monitor;

import java.util.ArrayList;
import java.util.List;

/** Algo que aconteceu com o nobreak. Nao usa Android, para poder ser testado. */
final class Evento {
    static final int QUEDA = 1, VOLTOU = 2, CHEIA = 3, BAIXA = 4, SEM_SINAL = 5, SINAL = 6;

    final long t; // segundos
    final int tipo, mv;

    Evento(long t, int tipo, int mv) {
        this.t = t;
        this.tipo = tipo;
        this.mv = mv;
    }

    /**
     * Decide, a cada leitura, se comecou (QUEDA) ou terminou (VOLTOU) uma queda; 0 = nada.
     * "antes" e "modo" sao estados do Detector; "lacuna" indica que ele acabou de recomecar.
     */
    static int transicao(boolean emQueda, int antes, int modo, boolean cheia, boolean lacuna) {
        if (!emQueda) return modo != antes && modo == Detector.DESCARREGANDO ? QUEDA : 0;
        if (modo == Detector.CARREGANDO || cheia) return VOLTOU;
        // A tensao voltou ao nivel de antes, sem chegar a aparecer como carga
        if (!lacuna && antes == Detector.DESCARREGANDO && modo == Detector.INDEFINIDO) return VOLTOU;
        return 0;
    }

    /**
     * Intervalos {inicio, fim} na bateria, com os eventos em ordem de tempo. Uma queda sem
     * volta registrada vai ate agora se ainda estiver acontecendo, ou ate a perda de sinal.
     */
    static List<long[]> naBateria(List<Evento> emOrdem, long agora, boolean aindaNaBateria) {
        List<long[]> r = new ArrayList<>();
        long inicio = -1, perdido = -1;
        boolean semContato = false;
        for (Evento e : emOrdem) {
            if (e.tipo == QUEDA) {
                if (inicio >= 0 && perdido >= 0) r.add(new long[]{inicio, perdido});
                inicio = e.t;
                perdido = -1;
                semContato = false;
            } else if (e.tipo == VOLTOU && inicio >= 0) {
                r.add(new long[]{inicio, e.t});
                inicio = -1;
                perdido = -1;
            } else if (e.tipo == SEM_SINAL) {
                semContato = true;
                if (inicio >= 0) perdido = e.t;
            } else if (e.tipo == SINAL) {
                semContato = false;
            }
        }
        if (inicio >= 0) {
            if (aindaNaBateria && !semContato) r.add(new long[]{inicio, agora});
            else if (perdido >= 0) r.add(new long[]{inicio, perdido});
        }
        return r;
    }

    /** Segundos dos intervalos que caem entre "de" e "ate". */
    static long somar(List<long[]> intervalos, long de, long ate) {
        long total = 0;
        for (long[] i : intervalos) {
            total += Math.max(0, Math.min(ate, i[1]) - Math.max(de, i[0]));
        }
        return total;
    }

    static int quedas(List<Evento> eventos, long de, long ate) {
        int n = 0;
        for (Evento e : eventos) {
            if (e.tipo == QUEDA && e.t >= de && e.t < ate) n++;
        }
        return n;
    }
}

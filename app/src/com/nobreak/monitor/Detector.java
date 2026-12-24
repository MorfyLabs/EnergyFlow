package com.nobreak.monitor;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Decide pela tensao se esta carregando ou descarregando. So muda de estado com
 * uma variacao que se mantem: picos e oscilacoes curtas sao ignorados.
 * Nao usa nada do Android, para poder ser testado no computador.
 */
final class Detector {
    static final int DESCARREGANDO = -1, INDEFINIDO = 0, CARREGANDO = 1;
    private static final int BLOCOS = 10; // tendencia lenta: 10 blocos de 1 minuto

    private final List<long[]> leituras = new ArrayList<>(); // {hora em ms, milivolts}
    int modo = INDEFINIDO;
    boolean cheia;
    private int base; // tensao de antes da mudanca, em mV

    /** Curva Li-ion 3S; o topo (100%) foi ajustado para este pack. */
    static int porcentagem(float pack) {
        float[] v = {3.30f, 3.50f, 3.60f, 3.70f, 3.80f, 3.90f, 4.00f, 4.10f, 12.41f / 3f}; // 12,41 V no pack = 100%
        int[] p = {0, 6, 12, 25, 45, 65, 80, 90, 100};
        float c = pack / 3f;
        if (c <= v[0]) return 0;
        for (int i = 1; i < v.length; i++) {
            if (c <= v[i]) {
                return (int) (p[i - 1] + (p[i] - p[i - 1]) * (c - v[i - 1]) / (v[i] - v[i - 1]) + 0.5f);
            }
        }
        return 100;
    }

    void limpar() {
        leituras.clear();
        modo = INDEFINIDO;
        cheia = false;
    }

    /** Verdadeiro depois de cerca de 2 minutos e meio de leituras, quando ja da para comparar. */
    boolean pronto() {
        return !leituras.isEmpty()
                && leituras.get(leituras.size() - 1)[0] - leituras.get(0)[0] >= 140000;
    }

    void adicionar(long agora, float volts) {
        // Depois de um minuto sem leitura, comeca de novo
        if (!leituras.isEmpty() && agora - leituras.get(leituras.size() - 1)[0] > 60000) limpar();
        leituras.add(new long[]{agora, Math.round(volts * 1000)});
        while (agora - leituras.get(0)[0] > BLOCOS * 60000L) leituras.remove(0);

        int[] recente = janela(agora, -1, 60000);
        int[] antes = janela(agora, 60000, 180000);
        boolean degrau = false;
        if (recente.length >= 20 && antes.length >= 40) {
            int a = mediana(antes), r = mediana(recente);
            // Exige que quase todo o ultimo minuto esteja acima (ou abaixo)
            if (r - a > 100 && fracaoAcima(recente, a + 70) >= 0.9f) {
                modo = CARREGANDO;
                base = a;
                degrau = true;
            } else if (a - r > 100 && 1 - fracaoAcima(recente, a - 70) >= 0.9f) {
                modo = DESCARREGANDO;
                base = a;
                degrau = true;
            }
        }
        if (!degrau) {
            tendenciaLenta(agora);
            // A tensao voltou ao ponto de partida: nao era mudanca de verdade
            if (recente.length >= 20) {
                int r = mediana(recente);
                if (modo == CARREGANDO && r < base + 40) modo = INDEFINIDO;
                if (modo == DESCARREGANDO && r > base - 40) modo = INDEFINIDO;
            }
        }
        int curta = mediana(janela(agora, -1, 30000));
        if (modo == DESCARREGANDO || curta < 12300) cheia = false;
        else if (curta >= 12410 && recente.length >= 20) cheia = true;
    }

    // Subida ou descida continua, minuto apos minuto
    private void tendenciaLenta(long agora) {
        int[] m = new int[BLOCOS];
        for (int i = 0; i < BLOCOS; i++) {
            int[] bloco = janela(agora, i == 0 ? -1 : i * 60000L, (i + 1) * 60000L);
            if (bloco.length < 10) return;
            m[BLOCOS - 1 - i] = mediana(bloco);
        }
        boolean sobe = true, desce = true;
        for (int i = 1; i < BLOCOS; i++) {
            if (m[i] < m[i - 1] - 10) sobe = false;
            if (m[i] > m[i - 1] + 10) desce = false;
        }
        // Alem de continua, a diferenca entre o fim e o comeco tem que ser clara
        int dif = (m[BLOCOS - 1] + m[BLOCOS - 2] + m[BLOCOS - 3] - m[0] - m[1] - m[2]) / 3;
        // Carga que parou de subir nao continua como "carregando"
        if (modo == CARREGANDO && dif < 10) modo = INDEFINIDO;
        // O meio tem que estar entre os dois: um pico em um bloco so nao e tendencia
        int meio = (m[4] + m[5] + m[6]) / 3 - (m[0] + m[1] + m[2]) / 3;
        boolean gradual = dif != 0 && Integer.signum(meio) == Integer.signum(dif)
                && Math.abs(meio) >= Math.abs(dif) / 4 && Math.abs(meio) <= Math.abs(dif) * 3 / 4;
        if (gradual && sobe && dif >= 35 && m[BLOCOS - 1] - m[0] >= 50) {
            modo = CARREGANDO;
            base = m[0];
        } else if (gradual && desce && dif <= -35 && m[0] - m[BLOCOS - 1] >= 50) {
            modo = DESCARREGANDO;
            base = m[0];
        }
    }

    // Leituras com idade maior que "de" e ate "ate" milissegundos
    private int[] janela(long agora, long de, long ate) {
        int[] v = new int[leituras.size()];
        int n = 0;
        for (long[] l : leituras) {
            long idade = agora - l[0];
            if (idade > de && idade <= ate) v[n++] = (int) l[1];
        }
        return Arrays.copyOf(v, n);
    }

    private static int mediana(int[] v) {
        if (v.length == 0) return 0;
        int[] c = v.clone();
        Arrays.sort(c);
        return c[c.length / 2];
    }

    private static float fracaoAcima(int[] v, int limite) {
        int n = 0;
        for (int x : v) if (x > limite) n++;
        return n / (float) v.length;
    }
}

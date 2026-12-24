package com.nobreak.monitor;

/**
 * Contas do grafico: janela de tempo, agrupamento e marcas dos eixos.
 * Tempos em segundos. Nao usa Android, para poder ser testado no computador.
 */
final class Eixo {
    static final long HORA = 3600, DIA = 86400;
    static final long MENOR_JANELA = 300; // 5 minutos

    private static final long[] GRUPOS = {60, 120, 300, 600, 900, 1800, HORA, 2 * HORA,
            3 * HORA, 6 * HORA, 12 * HORA, DIA, 2 * DIA, 7 * DIA};
    private static final long[] MARCAS = {60, 120, 300, 600, 900, 1800, HORA, 2 * HORA,
            3 * HORA, 6 * HORA, 12 * HORA, DIA, 2 * DIA, 5 * DIA, 7 * DIA, 14 * DIA, 30 * DIA,
            60 * DIA, 120 * DIA};
    private static final float[] VALORES = {0.02f, 0.05f, 0.1f, 0.2f, 0.25f, 0.5f, 1, 2, 5,
            10, 20, 25, 50};

    /**
     * Janela de um periodo pronto (1 h, 24 h...). Se o historico ainda e menor que o
     * periodo, encolhe ate ele, para a linha nao virar um risco no canto do grafico.
     * "primeiro" e a amostra mais antiga dentro do periodo, ou -1.
     */
    static long ajustar(long periodo, long primeiro, long agora) {
        if (primeiro < 0) return periodo;
        return Math.min(periodo, Math.max(MENOR_JANELA, agora - primeiro));
    }

    /** Instante em que um grupo e desenhado: o meio dele, sem sair de onde ha dados. */
    static long momento(long t, long grupo, long primeiro, long agora) {
        long meio = t + grupo / 2;
        if (primeiro >= 0) meio = Math.max(primeiro, meio);
        return Math.min(agora, meio);
    }

    /** Tamanho do grupo para desenhar no maximo "pontos" pontos na janela. */
    static long grupo(long janela, int pontos) {
        for (long g : GRUPOS) {
            if (janela / g <= pontos) return g;
        }
        return GRUPOS[GRUPOS.length - 1];
    }

    /** Posicao de um instante na janela, de 0 a 1. Subtrai antes: float nao guarda a hora. */
    static float fracao(long t, float deslocamento, long inicio, long duracao) {
        return (float) ((t - inicio + (double) deslocamento) / duracao);
    }

    /** Distancia entre pontos acima da qual falta dado: a linha e interrompida. */
    static long lacuna(long grupo) {
        return Math.max(660, grupo * 2 + 60);
    }

    /** Devolve {inicio, duracao} sem passar do agora nem voltar antes dos dados. */
    static long[] limitar(long inicio, long duracao, long primeiro, long agora) {
        long maior = Math.max(31 * DIA, agora - primeiro);
        duracao = Math.max(MENOR_JANELA, Math.min(maior, duracao));
        long minimo = Math.min(primeiro, agora - duracao);
        inicio = Math.max(minimo, Math.min(agora - duracao, inicio));
        return new long[]{inicio, duracao};
    }

    /** Intervalo entre as marcas do eixo do tempo. */
    static long passoTempo(long janela, int maximo) {
        for (long p : MARCAS) {
            if (janela / p <= maximo) return p;
        }
        return MARCAS[MARCAS.length - 1];
    }

    /** Primeira marca a partir do inicio, alinhada ao relogio local. */
    static long primeiraMarca(long inicio, long passo, long fuso) {
        long local = inicio + fuso;
        return Math.floorDiv(local + passo - 1, passo) * passo - fuso;
    }

    /** Intervalo entre as linhas do eixo dos valores. */
    static float passoValor(float faixa, int maximo) {
        for (float p : VALORES) {
            if (faixa / p <= maximo) return p;
        }
        return 100;
    }
}

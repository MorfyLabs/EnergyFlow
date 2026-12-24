package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.DashPathEffect;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Shader;
import android.os.SystemClock;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.view.View;
import android.view.ViewConfiguration;

import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

/**
 * Grafico do historico. No modo interativo aceita pinca (zoom), arrastar (navegar),
 * toque (ver um ponto), segurar e deslizar (percorrer) e toque duplo (voltar).
 */
final class GraficoView extends View {
    /** Resumo do trecho visivel, em volts ou em %. */
    static final class Resumo {
        int pontos;
        float min, med, max, variacao;
        long naBateria;
        int quedas;
    }

    private final float d;
    private final boolean interativo;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path linha = new Path(), faixa = new Path(), vao = new Path();
    private final Locale l = Locale.getDefault();
    private final SimpleDateFormat hora = new SimpleDateFormat("HH:mm", l);
    private final SimpleDateFormat dia = new SimpleDateFormat("dd/MM", l);
    private final SimpleDateFormat completo = new SimpleDateFormat("dd/MM HH:mm", l);

    private List<Banco.Ponto> pontos = new ArrayList<>();
    private List<Evento> eventos = new ArrayList<>();
    private long grupo = 60, carregadoDe, carregadoAte, primeiro = -1;
    private long primeiroNoPeriodo = -1;
    private long inicio, duracao = Eixo.HORA;
    private long periodo = Eixo.HORA; // escolhido nos botoes; 0 = tudo; -1 = zoom livre
    private boolean seguindo = true, percentual;
    private long cursor = -1;
    private boolean carregando, refazer;
    private long ultimaCarga;
    private int versaoVista = -1;
    private Runnable aoMudar;

    private ScaleGestureDetector pinca;
    private GestureDetector gestos;
    private float toqueX, toqueY, esquerda, direita;
    private boolean preso, houvePinca, percorrendo;
    private double resto; // fracao de segundo que sobrou ao arrastar

    GraficoView(Context c, boolean interativo) {
        super(c);
        this.interativo = interativo;
        d = getResources().getDisplayMetrics().density;
        inicio = Nucleo.agora() - duracao;
        p.setTypeface(Ui.fonte(c, Ui.NORMAL));
        setContentDescription("Gr\u00e1fico do hist\u00f3rico");
        if (interativo) prepararGestos(c);
    }

    void aoMudar(Runnable r) {
        aoMudar = r;
    }

    long periodo() {
        return periodo;
    }

    boolean percentual() {
        return percentual;
    }

    void definirPercentual(boolean sim) {
        percentual = sim;
        mudou();
    }

    /** Mostra os ultimos "segundos" (0 = todo o historico). */
    void definirPeriodo(long segundos) {
        periodo = segundos;
        primeiroNoPeriodo = -1;
        seguindo = true;
        cursor = -1;
        ajustarAoAgora();
        pedir();
        mudou();
    }

    /** Mostra o que ha de dados entre "de" e "ate", por exemplo num dia. */
    void definirTrecho(long de, long ate) {
        periodo = -1;
        Nucleo.DADOS.execute(() -> {
            final long a = Nucleo.banco.primeiroDesde(de), b = Nucleo.banco.ultimoAntes(ate);
            Nucleo.UI.post(() -> {
                if (a < 0 || a >= ate) {
                    aplicarJanela(de, ate - de);
                } else {
                    long dados = b + 60 - a;
                    long janela = Math.max(Eixo.MENOR_JANELA, dados);
                    aplicarJanela(a - (janela - dados) / 2, janela);
                }
            });
        });
    }

    void zoom(float fator) {
        long nova = Math.round(duracao / fator);
        long novoInicio = seguindo ? Nucleo.agora() - nova : inicio + (duracao - nova) / 2;
        periodo = -1;
        aplicarJanela(novoInicio, nova);
    }

    void mover(float fracao) {
        periodo = -1;
        aplicarJanela(inicio + Math.round(duracao * fracao), duracao);
    }

    void irParaAgora() {
        aplicarJanela(Nucleo.agora() - duracao, duracao);
    }

    String descricao() {
        long fim = inicio + duracao;
        String t = completo.format(new Date(inicio * 1000)) + "  at\u00e9  "
                + completo.format(new Date(fim * 1000));
        if (seguindo && periodo > 0 && duracao < periodo) {
            long min = duracao / 60;
            t += "\nHist\u00f3rico ainda curto: mostrando os \u00faltimos "
                    + (min < 60 ? min + " min" : min < 2880 ? (min / 60) + " h" : (min / 1440) + " dias");
        }
        return t;
    }

    private long primeiroConhecido() {
        return primeiro < 0 ? Nucleo.agora() : primeiro;
    }

    private void ajustarAoAgora() {
        long agora = Nucleo.agora();
        if (periodo == 0) {
            duracao = Math.max(Eixo.MENOR_JANELA, agora - primeiroConhecido());
        } else if (periodo > 0) {
            duracao = Eixo.ajustar(periodo, primeiroNoPeriodo, agora);
        }
        inicio = agora - duracao;
    }

    private void aplicarJanela(long de, long duracaoNova) {
        long agora = Nucleo.agora();
        long[] j = Eixo.limitar(de, duracaoNova, primeiroConhecido(), agora);
        inicio = j[0];
        duracao = j[1];
        seguindo = inicio + duracao >= agora - Math.max(5, duracao / 200);
        if (Eixo.grupo(duracao, 300) != grupo || inicio < carregadoDe
                || inicio + duracao > carregadoAte) {
            pedir();
        }
        mudou();
    }

    private void mudou() {
        invalidate();
        if (aoMudar != null) aoMudar.run();
    }

    /** Chamado a cada leitura: acompanha o relogio e recarrega de vez em quando. */
    void atualizar() {
        if (seguindo) {
            if (periodo == -1) inicio = Nucleo.agora() - duracao;
            else ajustarAoAgora();
        }
        if (versaoVista != Nucleo.versao || SystemClock.elapsedRealtime() - ultimaCarga >= 10000) {
            pedir();
        }
        invalidate();
    }

    /** Busca no banco o trecho visivel, com folga dos lados para arrastar. */
    void pedir() {
        if (carregando) {
            refazer = true;
            return;
        }
        carregando = true;
        ultimaCarga = SystemClock.elapsedRealtime();
        versaoVista = Nucleo.versao;
        final long g = Eixo.grupo(duracao, 300);
        final long de = inicio - duracao, ate = Math.min(inicio + 2 * duracao, Nucleo.agora() + 120);
        final long fuso = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000;
        final long pedido = periodo, desdePeriodo = Nucleo.agora() - periodo;
        Nucleo.DADOS.execute(() -> {
            final long noPeriodo = pedido > 0 ? Nucleo.banco.primeiroDesde(desdePeriodo) : -1;
            final List<Banco.Ponto> lidos = Nucleo.banco.agrupado(de - g, ate, g, fuso);
            final List<Evento> ev = Nucleo.banco.eventosDesde(de - 2 * Eixo.DIA);
            final long maisAntigo = Nucleo.banco.primeiro();
            Nucleo.UI.post(() -> {
                carregando = false;
                pontos = lidos;
                eventos = ev;
                grupo = g;
                carregadoDe = de;
                // o fim encostado no agora continua valendo enquanto o relogio anda
                carregadoAte = ate >= Nucleo.agora() ? Long.MAX_VALUE : ate;
                primeiro = maisAntigo;
                if (pedido == periodo) primeiroNoPeriodo = noPeriodo;
                if (periodo >= 0 && seguindo) ajustarAoAgora();
                mudou();
                if (refazer || (periodo >= 0 && seguindo && Eixo.grupo(duracao, 300) != grupo)) {
                    refazer = false;
                    pedir();
                }
            });
        });
    }

    private float valor(int mv) {
        return percentual ? Detector.porcentagem(mv / 1000f) : mv / 1000f;
    }

    private String formatar(float v) {
        return percentual ? Math.round(v) + "%" : String.format(l, "%.2f V", v);
    }

    Resumo resumo() {
        Resumo r = new Resumo();
        long fim = inicio + duracao;
        float soma = 0, primeiroValor = 0, ultimoValor = 0;
        for (Banco.Ponto q : pontos) {
            if (q.t + grupo <= inicio || q.t >= fim) continue;
            float med = valor(q.med);
            if (r.pontos == 0) {
                r.min = valor(q.min);
                r.max = valor(q.max);
                primeiroValor = med;
            }
            r.min = Math.min(r.min, valor(q.min));
            r.max = Math.max(r.max, valor(q.max));
            soma += med;
            ultimoValor = med;
            r.pontos++;
        }
        if (r.pontos > 0) {
            r.med = soma / r.pontos;
            r.variacao = ultimoValor - primeiroValor;
        }
        r.naBateria = Evento.somar(
                Evento.naBateria(eventos, Nucleo.agora(), Nucleo.naBateria()), inicio, fim);
        r.quedas = Evento.quedas(eventos, inicio, fim);
        return r;
    }

    // ---------------------------------------------------------------- toque

    private void prepararGestos(Context c) {
        pinca = new ScaleGestureDetector(c, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
            @Override
            public boolean onScale(ScaleGestureDetector s) {
                float largura = Math.max(1, direita - esquerda);
                float f = Math.max(0, Math.min(1, (s.getFocusX() - esquerda) / largura));
                long nova = Math.round(duracao / s.getScaleFactor());
                if (nova == duracao) return false; // acumula ate dar para perceber
                long foco = inicio + Math.round(duracao * f);
                periodo = -1;
                aplicarJanela(foco - Math.round(nova * f), nova);
                return true;
            }
        });
        pinca.setQuickScaleEnabled(false);
        gestos = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onDown(MotionEvent e) {
                return true;
            }

            @Override
            public boolean onScroll(MotionEvent a, MotionEvent b, float dx, float dy) {
                if (!preso || houvePinca) return false;
                double passo = dx / Math.max(1, direita - esquerda) * duracao + resto;
                long inteiro = (long) passo;
                resto = passo - inteiro;
                if (inteiro != 0) {
                    periodo = -1;
                    aplicarJanela(inicio + inteiro, duracao);
                }
                return true;
            }

            @Override
            public boolean onSingleTapUp(MotionEvent e) {
                cursor = tempoEm(e.getX());
                mudou();
                return true;
            }

            @Override
            public boolean onDoubleTap(MotionEvent e) {
                definirPeriodo(Eixo.HORA * 24);
                return true;
            }

            @Override
            public void onLongPress(MotionEvent e) {
                percorrendo = true;
                getParent().requestDisallowInterceptTouchEvent(true);
                cursor = tempoEm(e.getX());
                mudou();
            }
        });
    }

    private long tempoEm(float x) {
        float f = (x - esquerda) / Math.max(1, direita - esquerda);
        return inicio + Math.round(duracao * Math.max(0, Math.min(1, f)));
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        if (!interativo) return super.onTouchEvent(e);
        int acao = e.getActionMasked();
        if (acao == MotionEvent.ACTION_DOWN) {
            toqueX = e.getX();
            toqueY = e.getY();
            preso = false;
            houvePinca = false;
            percorrendo = false;
            resto = 0;
        } else if (acao == MotionEvent.ACTION_POINTER_DOWN) {
            preso = true;
            houvePinca = true;
            getParent().requestDisallowInterceptTouchEvent(true);
        } else if (acao == MotionEvent.ACTION_MOVE && !preso) {
            float dx = Math.abs(e.getX() - toqueX), dy = Math.abs(e.getY() - toqueY);
            // Arrasto na horizontal e do grafico; na vertical, rola a pagina
            if (dx > ViewConfiguration.get(getContext()).getScaledTouchSlop() && dx > dy) {
                preso = true;
                getParent().requestDisallowInterceptTouchEvent(true);
            }
        }
        pinca.onTouchEvent(e);
        if (percorrendo && acao == MotionEvent.ACTION_MOVE) {
            cursor = tempoEm(e.getX());
            mudou();
            return true;
        }
        gestos.onTouchEvent(e);
        return true;
    }

    // ---------------------------------------------------------------- desenho

    private void texto(Canvas c, String t, float x, float y, Paint.Align a, int cor, float tamanho) {
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setTextAlign(a);
        p.setTextSize(tamanho * d);
        p.setColor(cor);
        c.drawText(t, x, y, p);
    }

    @Override
    protected void onDraw(Canvas c) {
        float w = getWidth(), h = getHeight();
        esquerda = 44 * d;
        direita = w - 6 * d;
        float topo = 8 * d, base = h - 20 * d;
        float largura = direita - esquerda;
        long fim = inicio + duracao;

        // faixa de valores do que esta na tela
        float min = Float.MAX_VALUE, max = -Float.MAX_VALUE;
        for (Banco.Ponto q : pontos) {
            if (q.t + grupo < inicio || q.t > fim) continue;
            min = Math.min(min, valor(q.min));
            max = Math.max(max, valor(q.max));
        }
        boolean vazio = min > max;
        if (vazio) {
            min = 0;
            max = 1;
        }
        float minimaFaixa = percentual ? 10 : 0.2f;
        float meio = (min + max) / 2, metade = Math.max(max - min, minimaFaixa) * 0.58f;
        min = meio - metade;
        max = meio + metade;
        if (percentual && !vazio) {
            min = Math.max(0, min);
            max = Math.min(100, max);
            if (max - min < minimaFaixa) {
                if (min <= 0) max = min + minimaFaixa;
                else min = max - minimaFaixa;
            }
        }
        float escala = (base - topo) / (max - min);

        // linhas e valores do eixo vertical
        float passo = Eixo.passoValor(max - min, 4);
        for (float v = (float) Math.ceil(min / passo) * passo;
             !vazio && v <= max + passo / 1000; v += passo) {
            float y = base - (v - min) * escala;
            p.setShader(null);
            p.setStrokeWidth(d);
            p.setColor(Ui.alfa(Ui.TINTA, 0x22));
            c.drawLine(esquerda, y, direita, y, p);
            texto(c, percentual ? Math.round(v) + "%" : String.format(l, "%.2f", v),
                    esquerda - 6 * d, y + 4 * d, Paint.Align.RIGHT, Ui.alfa(Ui.TINTA, 0x99), 11);
        }

        // marcas do tempo
        long fuso = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000;
        long intervalo = Eixo.passoTempo(duracao, Math.max(2, (int) (largura / (64 * d))));
        for (long t = Eixo.primeiraMarca(inicio, intervalo, fuso); t <= fim; t += intervalo) {
            float x = esquerda + largura * (t - inicio) / duracao;
            p.setShader(null);
            p.setStrokeWidth(d);
            p.setColor(Ui.alfa(Ui.TINTA, 0x18));
            c.drawLine(x, topo, x, base, p);
            boolean meiaNoite = Math.floorMod(t + fuso, Eixo.DIA) == 0;
            String rotulo = intervalo >= Eixo.DIA || meiaNoite
                    ? dia.format(new Date(t * 1000)) : hora.format(new Date(t * 1000));
            float meiaLargura = 18 * d;
            texto(c, rotulo, Math.max(esquerda + meiaLargura / 2, Math.min(direita - meiaLargura, x)),
                    h - 4 * d, Paint.Align.CENTER, Ui.alfa(Ui.TINTA, 0x99), 11);
        }

        c.save();
        c.clipRect(esquerda, topo, direita, base);

        // periodos na bateria
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setColor(0x33FF6F8B);
        for (long[] i : Evento.naBateria(eventos, Nucleo.agora(), Nucleo.naBateria())) {
            if (i[1] < inicio || i[0] > fim) continue;
            float x1 = esquerda + largura * (i[0] - inicio) / duracao;
            float x2 = esquerda + largura * (i[1] - inicio) / duracao;
            c.drawRect(x1, topo, Math.max(x2, x1 + 2 * d), base, p);
        }

        // trechos continuos: faixa entre minima e maxima e linha da media
        int n = pontos.size(), comeco = 0;
        long lacuna = Eixo.lacuna(grupo);
        for (int i = 1; i <= n; i++) {
            if (i == n || pontos.get(i).t - pontos.get(i - 1).t > lacuna) {
                if (i < n) semDados(c, pontos.get(i - 1), pontos.get(i), min, escala, base, largura);
                trecho(c, comeco, i, min, escala, base, largura);
                comeco = i;
            }
        }

        if (interativo && cursor >= inicio && cursor <= fim) {
            desenharCursor(c, min, escala, topo, base, largura, lacuna);
        }
        c.restore();

        int visiveis = 0;
        for (Banco.Ponto q : pontos) {
            long m = momento(q);
            if (m >= inicio && m <= fim) visiveis++;
        }
        String aviso = null;
        if (primeiro < 0) {
            aviso = Nucleo.conectado ? "Juntando leituras..." : "Sem conex\u00e3o com o ESP32";
        } else if (vazio) {
            aviso = !Nucleo.conectado && seguindo ? "Sem conex\u00e3o com o ESP32"
                    : "Sem dados neste trecho";
        } else if (visiveis < 2 && seguindo) {
            aviso = "Juntando leituras...";
        }
        if (aviso != null) {
            texto(c, aviso, (esquerda + direita) / 2, topo + 24 * d, Paint.Align.CENTER, Ui.alfa(Ui.TINTA, 0xCC), 13);
        }
    }

    private long momento(Banco.Ponto q) {
        return Eixo.momento(q.t, grupo, primeiro, Nucleo.agora());
    }

    private float posX(Banco.Ponto q, float largura) {
        return esquerda + largura * Eixo.fracao(momento(q), 0, inicio, duracao);
    }

    /** Liga dois trechos com pontilhado fraco: ali nao houve leitura. */
    private void semDados(Canvas c, Banco.Ponto a, Banco.Ponto b, float min, float escala,
                          float base, float largura) {
        float x1 = posX(a, largura), y1 = base - (valor(a.med) - min) * escala;
        float x2 = posX(b, largura), y2 = base - (valor(b.med) - min) * escala;
        if (x2 <= esquerda || x1 >= direita || x2 <= x1) return;
        // Corta no que aparece: um pontilhado muito comprido pesa para desenhar
        float inclinacao = (y2 - y1) / (x2 - x1);
        if (x1 < esquerda) {
            y1 += inclinacao * (esquerda - x1);
            x1 = esquerda;
        }
        if (x2 > direita) {
            y2 -= inclinacao * (x2 - direita);
            x2 = direita;
        }
        vao.rewind();
        vao.moveTo(x1, y1);
        vao.lineTo(x2, y2);
        p.setShader(null);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(1.5f * d);
        p.setColor(Ui.alfa(Ui.TINTA, 0x77));
        p.setPathEffect(new DashPathEffect(new float[]{4 * d, 5 * d}, 0));
        c.drawPath(vao, p);
        p.setPathEffect(null);
    }

    private void trecho(Canvas c, int de, int ate, float min, float escala, float base, float largura) {
        if (ate <= de) return;
        Banco.Ponto primeiroDoTrecho = pontos.get(de);
        if (ate - de == 1) {
            p.setShader(null);
            p.setStyle(Paint.Style.FILL);
            p.setColor(Ui.VERDE);
            c.drawCircle(Math.min(posX(primeiroDoTrecho, largura), direita - 4 * d),
                    base - (valor(primeiroDoTrecho.med) - min) * escala, 4 * d, p);
            return;
        }
        linha.rewind();
        faixa.rewind();
        for (int i = de; i < ate; i++) {
            Banco.Ponto q = pontos.get(i);
            float x = posX(q, largura), y = base - (valor(q.med) - min) * escala;
            float cima = base - (valor(q.max) - min) * escala;
            if (i == de) {
                linha.moveTo(x, y);
                faixa.moveTo(x, cima);
            } else {
                linha.lineTo(x, y);
                faixa.lineTo(x, cima);
            }
        }
        for (int i = ate - 1; i >= de; i--) {
            Banco.Ponto q = pontos.get(i);
            faixa.lineTo(posX(q, largura), base - (valor(q.min) - min) * escala);
        }
        faixa.close();
        p.setStyle(Paint.Style.FILL);
        p.setColor(Ui.alfa(Ui.TINTA, 0xFF));
        p.setShader(new LinearGradient(esquerda, 0, direita, 0, 0x5535E0A1, 0x55A594FF,
                Shader.TileMode.CLAMP));
        c.drawPath(faixa, p);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(2.8f * d);
        p.setStrokeCap(Paint.Cap.ROUND);
        p.setStrokeJoin(Paint.Join.ROUND);
        p.setShader(new LinearGradient(esquerda, 0, direita, 0, Ui.VERDE, Ui.LILAS,
                Shader.TileMode.CLAMP));
        c.drawPath(linha, p);
        p.setShader(null);
    }

    private void desenharCursor(Canvas c, float min, float escala, float topo, float base,
                                float largura, long lacuna) {
        float x = esquerda + largura * (cursor - inicio) / duracao;
        p.setShader(null);
        p.setStrokeWidth(d);
        p.setColor(Ui.alfa(Ui.TINTA, 0xCC));
        c.drawLine(x, topo, x, base, p);

        Banco.Ponto perto = null;
        for (Banco.Ponto q : pontos) {
            if (perto == null || Math.abs(momento(q) - cursor) < Math.abs(momento(perto) - cursor)) {
                perto = q;
            }
        }
        boolean temDado = perto != null && Math.abs(momento(perto) - cursor) <= lacuna;
        String l1 = completo.format(new Date((temDado ? perto.t : cursor) * 1000));
        String l2 = "sem dados", l3 = "";
        if (temDado) {
            float y = base - (valor(perto.med) - min) * escala;
            p.setStyle(Paint.Style.FILL);
            p.setColor(Ui.alfa(Ui.TINTA, 0xFF));
            c.drawCircle(posX(perto, largura), y, 4 * d, p);
            l2 = String.format(l, "%.2f V  \u2022  %d%%", perto.med / 1000f,
                    Detector.porcentagem(perto.med / 1000f));
            l3 = "de " + formatar(valor(perto.min)) + " a " + formatar(valor(perto.max));
        }
        float lx = x + 150 * d < direita ? x + 8 * d : x - 150 * d;
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setColor(Ui.claro ? 0xFAFFFFFF : 0xF21B2348);
        c.drawRoundRect(new RectF(lx, topo + 4 * d, lx + 142 * d, topo + 62 * d), 10 * d, 10 * d, p);
        texto(c, l1, lx + 10 * d, topo + 20 * d, Paint.Align.LEFT, Ui.alfa(Ui.TINTA, 0xAA), 11);
        texto(c, l2, lx + 10 * d, topo + 38 * d, Paint.Align.LEFT, Ui.alfa(Ui.TINTA, 0xFF), 13);
        texto(c, l3, lx + 10 * d, topo + 54 * d, Paint.Align.LEFT, Ui.alfa(Ui.TINTA, 0xAA), 11);
    }
}

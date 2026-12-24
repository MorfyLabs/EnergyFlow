package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PathMeasure;
import android.graphics.RadialGradient;
import android.graphics.RectF;
import android.graphics.Shader;
import android.os.SystemClock;
import android.view.View;

/**
 * O mascote da bateria: corpo cheio de liquido, rostinho e anel de carga. Ha onze modelos,
 * cada um com o seu jeito de se mexer, e efeitos para a energia entrando ou saindo.
 */
final class MedidorView extends View {
    static final int DORMINDO = 0, FELIZ = 1, CARREGANDO = 2, ATENTO = 3, PREOCUPADO = 4;
    static final int BOLHA = 0, QUADRADINHO = 1, PILHA = 2, GATINHO = 3, CORACAO = 4, NUVEM = 5,
            FANTASMA = 6, CAFE = 7, ROBO = 8, PLANETA = 9, LAMPADA = 10;
    static final String[] MODELOS = {"Bolha", "Quadradinho", "Pilha", "Gatinho", "Cora\u00e7\u00e3o",
            "Nuvem", "Fantasminha", "Cafezinho", "Robozinho", "Planeta", "L\u00e2mpada"};

    // por modelo: tamanho do corpo, altura do numero, altura do rosto, letra e rosto
    private static final float[] ESCALA = {.93f, .93f, .93f, .88f, .85f, .85f, .86f, .76f, .82f, .86f, .81f};
    private static final float[] NUMERO = {-.08f, -.08f, -.06f, -.04f, -.12f, -.02f, -.18f, .07f, -.02f, -.06f, -.16f};
    private static final float[] ROSTO = {.34f, .34f, .40f, .40f, .22f, .34f, .26f, .50f, .40f, .24f, .24f};
    private static final float[] LETRA = {.54f, .54f, .46f, .52f, .46f, .50f, .50f, .50f, .50f, .42f, .44f};
    private static final float[] CARA = {1, 1, .9f, 1, 1, 1, 1, 1, 1, .78f, .85f};

    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path forma = new Path(), parte = new Path(), corpo = new Path(), anel = new Path(),
            onda = new Path(), traco = new Path(), trecho = new Path();
    private final Matrix m = new Matrix();
    private final PathMeasure medida = new PathMeasure();
    private final float[][] pontos = new float[240][2];
    private final RectF r = new RectF(), limites = new RectF(), unidade = new RectF();
    private final float d;

    private float alvo, nivel, agitacao, pulo;
    private boolean valido;
    private int humor = DORMINDO, fluxo, cor = Ui.VERDE, cor2 = Ui.AZUL, tinta;
    private long antes;
    private int estilo;
    private float cx, cy, s, t; // centro, tamanho e relogio em segundos
    private final long inicio = SystemClock.uptimeMillis();
    private boolean parado; // miniatura: desenha uma vez e nao se mexe

    // guardados entre os quadros para nao recriar nada 60 vezes por segundo
    private int formaEstilo = -1, corHalo, corLiquido, corLiquido2;
    private float formaX, formaY, formaS;
    private Shader luz, tintaLiquido;
    private final Matrix ajuste = new Matrix();
    private int numeroDe = -1;
    private String numeroTexto = "";

    MedidorView(Context c) {
        super(c);
        d = getResources().getDisplayMetrics().density;
        setMinimumHeight(Math.round(210 * d));
    }

    /** Para as miniaturas da escolha do modelo. */
    void parado() {
        parado = true;
        invalidate();
    }

    void modelo(int qual) {
        estilo = Math.max(0, Math.min(MODELOS.length - 1, qual));
        pulo = 1;
        invalidate();
    }

    /** Esvazia para o liquido subir de novo. */
    void reanimar() {
        nivel = 0;
        antes = 0;
        pulo = 1;
        invalidate();
    }

    /** "fluxo": 1 com energia entrando, -1 saindo, 0 parado. */
    void definir(int porcento, boolean conectado, int humorNovo, int limite, int fluxoNovo) {
        float novo = conectado ? porcento : 0;
        if (Math.abs(novo - alvo) >= 1) agitacao = Math.min(1, agitacao + Math.abs(novo - alvo) / 25f);
        int h = conectado ? humorNovo : DORMINDO;
        if (h != humor) pulo = 1;
        valido = conectado;
        alvo = novo;
        humor = h;
        fluxo = conectado ? fluxoNovo : 0;
        if (conectado && porcento <= limite) {
            cor = Ui.VERMELHO;
            cor2 = Ui.ROSA;
        } else if (fluxo > 0) {
            cor = Ui.AZUL;
            cor2 = Ui.LILAS;
        } else if (fluxo < 0) {
            cor = Ui.AMARELO;
            cor2 = 0xFFFF9466;
        } else {
            cor = Ui.VERDE;
            cor2 = Ui.AZUL;
        }
        setContentDescription(conectado ? "Bateria em " + porcento + "%" : "Sem leitura");
        invalidate();
    }

    // ---------------------------------------------------------------- pincel

    private void preencher(int c) {
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setColor(c);
    }

    private void riscar(int c, float largura) {
        p.setShader(null);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeCap(Paint.Cap.ROUND);
        p.setStrokeJoin(Paint.Join.ROUND);
        p.setStrokeWidth(largura);
        p.setColor(c);
    }

    private static int a(int c, float alfa) {
        return Ui.alfa(c, Math.round(255 * Math.max(0, Math.min(1, alfa))));
    }

    private static float seno(float x) {
        return (float) Math.sin(x);
    }

    private static float cosseno(float x) {
        return (float) Math.cos(x);
    }

    private void escrever(Canvas c, String texto, float x, float y, float tamanho, int peso, int tom) {
        preencher(tom);
        p.setTextAlign(Paint.Align.CENTER);
        p.setTypeface(Ui.fonte(getContext(), peso));
        p.setTextSize(tamanho);
        c.drawText(texto, x, y, p);
    }

    private void brilhinho(Canvas c, float x, float y, float tam, int tom) {
        traco.reset();
        traco.moveTo(x, y - tam);
        traco.quadTo(x, y, x + tam, y);
        traco.quadTo(x, y, x, y + tam);
        traco.quadTo(x, y, x - tam, y);
        traco.quadTo(x, y, x, y - tam);
        preencher(tom);
        c.drawPath(traco, p);
    }

    private void raioEletrico(Canvas c, float x, float y, float tam, int tom) {
        traco.reset();
        traco.moveTo(x + tam * .15f, y - tam);
        traco.lineTo(x - tam * .55f, y + tam * .15f);
        traco.lineTo(x - tam * .05f, y + tam * .15f);
        traco.lineTo(x - tam * .2f, y + tam);
        traco.lineTo(x + tam * .55f, y - tam * .2f);
        traco.lineTo(x + tam * .05f, y - tam * .2f);
        traco.close();
        preencher(tom);
        c.drawPath(traco, p);
    }

    private void coracaozinho(Canvas c, float x, float y, float tam, int tom) {
        traco.reset();
        traco.moveTo(x, y + tam);
        traco.cubicTo(x - tam * 1.6f, y - tam * .1f, x - tam * .7f, y - tam * 1.3f, x, y - tam * .45f);
        traco.cubicTo(x + tam * .7f, y - tam * 1.3f, x + tam * 1.6f, y - tam * .1f, x, y + tam);
        preencher(tom);
        c.drawPath(traco, p);
    }

    // ---------------------------------------------------------------- formas

    /** Contorno de cada modelo, em coordenadas de -1 a 1. Alguns mudam a cada quadro. */
    private void desenharForma() {
        forma.reset();
        switch (estilo) {
            case QUADRADINHO:
                r.set(-.94f, -.94f, .94f, .94f);
                forma.addRoundRect(r, .46f, .46f, Path.Direction.CW);
                break;
            case PILHA:
                r.set(-.70f, -.87f, .70f, 1.02f);
                forma.addRoundRect(r, .30f, .30f, Path.Direction.CW);
                parte.reset();
                r.set(-.30f, -1.05f, .30f, -.76f);
                parte.addRoundRect(r, .09f, .09f, Path.Direction.CW);
                forma.op(parte, Path.Op.UNION);
                break;
            case GATINHO:
                forma.addCircle(0, .08f, .92f, Path.Direction.CW);
                for (int lado = -1; lado <= 1; lado += 2) {
                    parte.reset();
                    parte.moveTo(lado * .88f, -.20f);
                    parte.lineTo(lado * .83f, -.90f);
                    parte.quadTo(lado * .80f, -1.10f, lado * .62f, -1.0f);
                    parte.lineTo(lado * .18f, -.70f);
                    parte.close();
                    forma.op(parte, Path.Op.UNION);
                }
                break;
            case CORACAO:
                forma.moveTo(0, -.55f);
                forma.cubicTo(.22f, -1.08f, 1.10f, -1.02f, 1.10f, -.30f);
                forma.cubicTo(1.10f, .30f, .52f, .66f, 0, 1.02f);
                forma.cubicTo(-.52f, .66f, -1.10f, .30f, -1.10f, -.30f);
                forma.cubicTo(-1.10f, -1.02f, -.22f, -1.08f, 0, -.55f);
                forma.close();
                break;
            case NUVEM:
                r.set(-.62f, -.05f, .62f, .76f);
                forma.addRoundRect(r, .2f, .2f, Path.Direction.CW);
                float[][] bolas = {{-.60f, .24f, .52f}, {.62f, .26f, .50f}, {-.20f, -.20f, .66f},
                        {.38f, -.08f, .54f}};
                for (int i = 0; i < bolas.length; i++) {
                    parte.reset();
                    parte.addCircle(bolas[i][0], bolas[i][1], bolas[i][2], Path.Direction.CW);
                    forma.op(parte, Path.Op.UNION);
                }
                break;
            case FANTASMA:
                forma.moveTo(-.88f, .92f);
                forma.lineTo(-.88f, -.10f);
                forma.cubicTo(-.88f, -.66f, -.50f, -1.04f, 0, -1.04f);
                forma.cubicTo(.50f, -1.04f, .88f, -.66f, .88f, -.10f);
                forma.lineTo(.88f, .92f);
                // a barra ondula
                for (int i = 1; i <= 24; i++) {
                    float x = .88f - 1.76f * i / 24f;
                    float borda = seno(i / 24f * (float) Math.PI); // as pontas ficam paradas
                    float y = .92f + .13f * Math.abs(seno(i * (float) Math.PI / 8))
                            + .045f * borda * seno(t * 4 + i * .7f);
                    forma.lineTo(x, y);
                }
                forma.close();
                break;
            case CAFE:
                forma.moveTo(-.86f, -.52f);
                forma.quadTo(-.86f, -.60f, -.76f, -.60f);
                forma.lineTo(.56f, -.60f);
                forma.quadTo(.66f, -.60f, .66f, -.52f);
                forma.lineTo(.66f, .36f);
                forma.cubicTo(.66f, .72f, .40f, .92f, .08f, .92f);
                forma.lineTo(-.28f, .92f);
                forma.cubicTo(-.60f, .92f, -.86f, .72f, -.86f, .36f);
                forma.close();
                break;
            case ROBO:
                r.set(-.86f, -.68f, .86f, .96f);
                forma.addRoundRect(r, .30f, .30f, Path.Direction.CW);
                break;
            case PLANETA:
                forma.addCircle(0, 0, .80f, Path.Direction.CW);
                break;
            case LAMPADA:
                forma.moveTo(0, -.98f);
                forma.cubicTo(.52f, -.98f, .90f, -.62f, .90f, -.14f);
                forma.cubicTo(.90f, .24f, .56f, .40f, .46f, .72f);
                forma.quadTo(.44f, .84f, .32f, .84f);
                forma.lineTo(-.32f, .84f);
                forma.quadTo(-.44f, .84f, -.46f, .72f);
                forma.cubicTo(-.56f, .40f, -.90f, .24f, -.90f, -.14f);
                forma.cubicTo(-.90f, -.62f, -.52f, -.98f, 0, -.98f);
                forma.close();
                break;
            default:
                forma.addCircle(0, 0, 1, Path.Direction.CW);
        }
    }

    /** Anel em volta do corpo, comecando no alto ao centro e no sentido do relogio. */
    private void desenharAnel(float folga) {
        medida.setPath(forma, true);
        // o fantasma e refeito a cada quadro: menos pontos
        int n = estilo == FANTASMA ? 96 : 160, inicio = 0;
        float melhor = Float.MAX_VALUE;
        for (int i = 0; i < n; i++) {
            medida.getPosTan(medida.getLength() * i / n, pontos[i], null);
            float nota = Math.abs(pontos[i][0]) * 40 + pontos[i][1];
            if (nota < melhor) {
                melhor = nota;
                inicio = i;
            }
        }
        int passo = pontos[(inicio + 3) % n][0] >= pontos[inicio][0] ? 1 : -1;
        anel.reset();
        anel.moveTo(pontos[inicio][0], pontos[inicio][1]);
        for (int k = 1; k <= n; k++) {
            float[] q = pontos[Math.floorMod(inicio + passo * k, n)];
            anel.lineTo(q[0], q[1]);
        }
        forma.computeBounds(unidade, true);
        float g = folga / s;
        m.setScale(1 + 2 * g / unidade.width(), 1 + 2 * g / unidade.height(),
                unidade.centerX(), unidade.centerY());
        m.postScale(s, s);
        m.postTranslate(cx, cy);
        anel.transform(m);
    }

    // ---------------------------------------------------------------- desenho

    @Override
    protected void onDraw(Canvas c) {
        long agora = SystemClock.uptimeMillis();
        float dt = antes == 0 ? .016f : Math.min(.1f, (agora - antes) / 1000f);
        antes = agora;
        // conta desde que a tela abriu: com um numero grande a animacao engasga
        t = parado ? 1 : (agora - inicio) % 3_600_000L / 1000f;
        nivel += (alvo - nivel) * (1 - (float) Math.exp(-dt * 2.6f));
        if (parado || Math.abs(alvo - nivel) < 0.3f) nivel = alvo;
        agitacao *= (float) Math.exp(-dt * 1.4f);
        pulo *= (float) Math.exp(-dt * 3.2f);
        if (parado) agitacao = pulo = 0;

        cx = getWidth() / 2f;
        cy = getHeight() / 2f;
        float raio = Math.min(Math.min(getWidth(), getHeight()) / 2f - 3 * d, 150 * d);
        if (raio <= 0) return;
        float esp = Math.min(9 * d, raio * .065f);
        s = (raio - esp * 1.9f) * ESCALA[estilo];
        boolean grande = !parado && raio > 70 * d;

        if (!parado) halo(c);
        if (grande && valido) energia(c, false);

        c.save();
        if (!parado) mexer(c);
        enfeite(c, false);

        if (estilo != formaEstilo || s != formaS || cx != formaX || cy != formaY
                || estilo == FANTASMA && !parado) {
            formaEstilo = estilo;
            formaS = s;
            formaX = cx;
            formaY = cy;
            desenharForma();
            ajuste.setScale(s, s);
            ajuste.postTranslate(cx, cy);
            forma.transform(ajuste, corpo);
            desenharAnel(esp * 1.55f);
            corpo.computeBounds(limites, true);
            tintaLiquido = null;
        }

        desenharArco(c, esp);
        preencher(Ui.claro ? 0xFFFFFFFF : estilo == PLANETA ? 0xFF151B38 : 0xCC151B38);
        c.drawPath(corpo, p);
        liquido(c);
        conteudo(c);
        enfeite(c, true);
        c.restore();

        if (grande) energia(c, true);
        // acompanha a tela do celular; some junto quando a aba nao esta visivel
        if (!parado && isShown()) postInvalidateOnAnimation();
    }

    /** O jeito de se mexer de cada modelo. */
    private void mexer(Canvas c) {
        float sx = 1, sy = 1, dx = 0, dy = 0, giro = 0, pe = cy + s;
        switch (estilo) {
            case BOLHA: // gelatina
                sx = 1 + .022f * seno(t * 2.4f);
                sy = 1 - .022f * seno(t * 2.4f);
                dy = s * .015f * seno(t * 1.2f);
                break;
            case QUADRADINHO: { // pulinho com amassada
                float f = t % 2.8f;
                if (f < .55f) {
                    float h = seno(f / .55f * (float) Math.PI);
                    dy = -s * .09f * h;
                    sx = 1 - .025f * h;
                    sy = 1 + .03f * h;
                } else if (f < .85f) {
                    float h = seno((f - .55f) / .30f * (float) Math.PI);
                    sx = 1 + .05f * h;
                    sy = 1 - .06f * h;
                }
                break;
            }
            case PILHA: // vibra quando carrega, balanca quando parada
                if (fluxo > 0) dx = s * .012f * seno(t * 34) * (seno(t * 2.2f) > .3f ? 1 : 0);
                giro = 2.2f * seno(t * 1.3f);
                break;
            case GATINHO: // respira e inclina a cabeca
                sy = 1 + .02f * seno(t * 2);
                sx = 1 - .01f * seno(t * 2);
                giro = 4 * seno(t * .7f) * Math.abs(seno(t * .35f));
                break;
            case CORACAO: { // tum-tum
                float ritmo = humor == PREOCUPADO ? .75f : fluxo > 0 ? .95f : 1.4f;
                float f = (t % ritmo) / ritmo;
                float bate = f < .15f ? seno(f / .15f * (float) Math.PI)
                        : f > .2f && f < .35f ? .6f * seno((f - .2f) / .15f * (float) Math.PI) : 0;
                sx = sy = 1 + .06f * bate;
                pe = cy;
                break;
            }
            case NUVEM: // flutua de um lado para o outro
                sx = 1 + .02f * seno(t * 1.6f);
                sy = 1 - .015f * seno(t * 1.6f);
                dx = s * .06f * seno(t * .9f);
                dy = s * .04f * seno(t * 1.8f);
                break;
            case FANTASMA: // sobe e desce, inclinando
                dy = s * .08f * seno(t * 2);
                giro = 3.5f * seno(t * 1.1f);
                break;
            case CAFE: // balancinho no pires
                giro = 1.6f * seno(t * 2.6f) * (.4f + .6f * Math.abs(seno(t * .5f)));
                pe = cy + s * 1.15f;
                break;
            case ROBO: { // passos de robo: inclina aos degraus
                float f = seno(t * 1.7f);
                giro = f > .5f ? 3 : f < -.5f ? -3 : f * 6;
                break;
            }
            case PLANETA: // gravidade zero
                dx = s * .04f * cosseno(t * .8f);
                dy = s * .04f * seno(t * .8f);
                break;
            case LAMPADA: // pendurada
                giro = 4.5f * seno(t * 1.5f);
                pe = cy - s * 1.1f;
                break;
            default:
                break;
        }
        if (humor == DORMINDO) { // dormindo, so respira
            sx = 1;
            sy = 1 + .012f * seno(t * 1.3f);
            dx = dy = giro = 0;
            pe = cy + s;
        }
        sx *= 1 + .07f * pulo * seno(pulo * 14);
        sy *= 1 - .07f * pulo * seno(pulo * 14);
        c.translate(dx, dy);
        c.rotate(giro, cx, pe);
        c.scale(sx, sy, cx, pe);
    }

    private void halo(Canvas c) {
        if (!valido) return;
        float forca = fluxo > 0 ? .26f + .10f * seno(t * 4)
                : humor == PREOCUPADO ? .20f + .16f * Math.max(0, seno(t * 5)) : .13f + .03f * seno(t * 1.5f);
        float alcance = s * 1.45f;
        if (luz == null || corHalo != cor) {
            corHalo = cor;
            luz = new RadialGradient(0, 0, 1, new int[]{a(cor, 1), a(cor, .5f), a(cor, 0)},
                    new float[]{0, .65f, 1}, Shader.TileMode.CLAMP);
        }
        ajuste.setScale(alcance, alcance);
        ajuste.postTranslate(cx, cy);
        luz.setLocalMatrix(ajuste);
        preencher(0xFFFFFFFF);
        p.setShader(luz);
        p.setAlpha(Math.round(255 * forca));
        c.drawCircle(cx, cy, alcance, p);
        p.setShader(null);
    }

    /** Faiscas entrando (carregando), saindo (na bateria) ou estrelinhas (cheia). */
    private void energia(Canvas c, boolean frente) {
        float longeX = Math.min(getWidth() / 2f - 4 * d, s * 1.75f);
        float longeY = Math.min(getHeight() / 2f - 2 * d, s * 1.3f);
        if (fluxo != 0 && valido) {
            int n = fluxo > 0 ? 16 : 8;
            for (int i = frente ? 0 : 1; i < n; i += 2) {
                float v = (t * (fluxo > 0 ? .75f : .32f) + i * .618f) % 1f;
                float ang = i * 2.399f + (fluxo > 0 ? v * 1.1f : -v * .5f);
                // entrando: de fora para a borda; saindo: da borda para fora
                float q = fluxo > 0 ? 1 - v * v : v;
                float rx = s * 1.02f + (longeX - s * 1.02f) * q, ry = s * 1.02f + (longeY - s * 1.02f) * q;
                float x = cx + rx * cosseno(ang), y = cy + ry * seno(ang);
                float forca = fluxo > 0 ? Math.min(1, v * 3) : 1 - v;
                float volta = fluxo > 0 ? ang - .16f : ang + .08f;
                float q2 = fluxo > 0 ? Math.min(1, q + .22f) : Math.max(0, q - .14f);
                float rx2 = s * 1.02f + (longeX - s * 1.02f) * q2, ry2 = s * 1.02f + (longeY - s * 1.02f) * q2;
                riscar(a(i % 4 < 2 ? cor : cor2, forca * .75f), s * .028f);
                c.drawLine(x, y, cx + rx2 * cosseno(volta), cy + ry2 * seno(volta), p);
                preencher(a(cor, forca));
                c.drawCircle(x, y, s * (.022f + .01f * (i % 3)), p);
            }
            if (fluxo > 0 && frente) {
                for (int i = 0; i < 2; i++) { // raiozinhos caindo para dentro
                    float v = (t * .7f + i * .5f) % 1f;
                    float lado = i == 0 ? -1 : 1;
                    float x = cx + lado * (longeX * .92f - (longeX * .92f - s * .9f) * v);
                    float y = cy - longeY * .75f + longeY * .45f * v * v;
                    raioEletrico(c, x, y, s * .11f * (1 - v * .35f), a(Ui.AMARELO, seno(v * (float) Math.PI)));
                }
            }
        }
        if (frente && valido && humor == FELIZ && alvo >= 99) {
            for (int i = 0; i < 9; i++) {
                float v = (t * .55f + i * .37f) % 1f;
                float ang = i * 2.399f;
                brilhinho(c, cx + longeX * .86f * cosseno(ang), cy + longeY * .9f * seno(ang),
                        s * .10f * seno(v * (float) Math.PI), a(i % 2 == 0 ? Ui.AMARELO : cor, .95f));
            }
        }
    }

    private void desenharArco(Canvas c, float esp) {
        riscar(Ui.alfa(Ui.TINTA, 0x17), esp);
        c.drawPath(anel, p);
        if (!valido) return;
        medida.setPath(anel, false);
        float total = medida.getLength();
        float feito = total * Math.max(.01f, nivel / 100f);
        trecho.reset();
        medida.getSegment(0, feito, trecho, true);
        riscar(a(cor, .18f + (fluxo > 0 ? .12f * (1 + seno(t * 6)) : 0)), esp * 1.9f);
        c.drawPath(trecho, p);
        riscar(cor, esp);
        c.drawPath(trecho, p);
        if (fluxo == 0) return;
        // luzes correndo pelo anel: para a frente carregando, para tras descarregando
        for (int i = 0; i < 3; i++) {
            float v = (t * .45f + i / 3f) % 1f;
            float fim = fluxo > 0 ? v * feito : (1 - v) * feito;
            trecho.reset();
            medida.getSegment(Math.max(0, fim - total * .05f), fim, trecho, true);
            riscar(a(0xFFFFFF, seno(v * (float) Math.PI) * .85f), esp * .5f);
            c.drawPath(trecho, p);
        }
    }

    private void liquido(Canvas c) {
        c.save();
        c.clipPath(corpo);
        float base = limites.bottom, alt = limites.height();
        float y = base - alt * nivel / 100f;
        float onduzinha = nivel >= 99 || nivel <= 1 ? 2 * d : s * (.035f + .09f * agitacao
                + (fluxo > 0 ? .02f : 0));
        float esq = limites.left - 4, larg = limites.width() + 8;
        float inclina = s * .06f * agitacao * seno(t * 7);
        for (int camada = 0; camada < 2; camada++) {
            onda.reset();
            onda.moveTo(esq, base + s);
            for (int i = 0; i <= 40; i++) {
                float fase = i / 6.5f + t * (camada == 0 ? 2.1f : 3.0f) * (fluxo < 0 ? -.6f : 1) + camada * 2.2f;
                onda.lineTo(esq + larg * i / 40f, y + onduzinha * seno(fase) + inclina * (i / 20f - 1));
            }
            onda.lineTo(esq + larg, base + s);
            onda.close();
            int alfa = Ui.claro ? (camada == 0 ? 0x33 : 0x80) : (camada == 0 ? 0x55 : 0xE0);
            if (tintaLiquido == null || corLiquido != cor || corLiquido2 != cor2) {
                corLiquido = cor;
                corLiquido2 = cor2;
                tintaLiquido = new LinearGradient(limites.left, limites.top, limites.right, base,
                        cor, cor2, Shader.TileMode.CLAMP);
            }
            preencher(0xFFFFFFFF);
            p.setShader(tintaLiquido);
            p.setAlpha(alfa);
            c.drawPath(onda, p);
        }
        if (fluxo > 0) {
            // o nivel "enchendo": ondas de luz que sobem da superficie ate o alto
            for (int i = 0; i < 3; i++) {
                float v = (t * .6f + i / 3f) % 1f;
                float yy = y - (y - limites.top) * v;
                traco.reset();
                for (int k = 0; k <= 30; k++) {
                    float x = esq + larg * k / 30f, h = yy + onduzinha * seno(k / 5f + t * 3 + i);
                    if (k == 0) traco.moveTo(x, h);
                    else traco.lineTo(x, h);
                }
                riscar(a(cor, .55f * (1 - v)), s * .03f);
                c.drawPath(traco, p);
            }
            for (int i = 0; i < 9; i++) { // bolhinhas
                float v = (t * (.22f + i * .025f) + i * .37f) % 1f;
                preencher(a(0xFFFFFF, .55f * (1 - v)));
                c.drawCircle(cx + s * .66f * seno(i * 2.4f) + s * .03f * seno(t * 3 + i),
                        base - (base - y) * v, s * (.016f + .01f * (i % 3)), p);
            }
            if (estilo == PILHA) { // faixas de carga subindo
                for (int i = 0; i < 4; i++) {
                    float h = base - (base - y) * ((t * .5f + i * .25f) % 1f);
                    preencher(a(0xFFFFFF, .18f));
                    r.set(limites.left, h - s * .05f, limites.right, h);
                    c.drawRect(r, p);
                }
            }
        }
        riscar(Ui.claro ? 0x1A263066 : 0x40FFFFFF, s * .04f);
        r.set(cx - s * .74f, cy - s * .70f, cx + s * .74f, cy + s * .78f);
        c.drawArc(r, 200, 40 + 4 * seno(t), false, p);
        c.restore();
    }

    private void conteudo(Canvas c) {
        tinta = Ui.claro ? Ui.BRANCO : 0xFFFFFFFF;
        int inteiro = valido ? Math.round(nivel) : -2;
        if (inteiro != numeroDe) {
            numeroDe = inteiro;
            numeroTexto = valido ? inteiro + "%" : "--";
        }
        String numero = numeroTexto;
        escrever(c, numero, cx, cy + s * NUMERO[estilo], s * LETRA[estilo], Ui.FORTE, tinta);
        float y = cy + s * ROSTO[estilo];
        rosto(c, cx, y, s * CARA[estilo]);
        if (estilo == GATINHO) { // bigodes mexendo
            riscar(tinta, s * .022f);
            float by = y + s * .08f;
            for (int lado = -1; lado <= 1; lado += 2) {
                for (int k = 0; k < 2; k++) {
                    float mexe = s * .03f * seno(t * 5 + k * 1.5f + lado);
                    c.drawLine(cx + lado * s * .47f, by + k * s * .08f,
                            cx + lado * s * .70f, by - s * .03f + k * s * .15f + mexe, p);
                }
            }
        }
    }

    private void rosto(Canvas c, float x0, float y0, float base) {
        float olhoX = base * .24f, u = base * .052f;
        boolean piscando = t % 4.2f < .14f;
        float olhar = humor == ATENTO ? u * .7f * (seno(t * 1.9f) > 0 ? 1 : -1)
                : u * .25f * seno(t * .8f);
        float boca = seno(t * 3) * .12f;
        for (int lado = -1; lado <= 1; lado += 2) {
            float x = x0 + lado * olhoX;
            if (humor == DORMINDO || piscando) {
                riscar(tinta, u * .6f);
                c.drawLine(x - u, y0, x + u, y0, p);
            } else if (humor == CARREGANDO) { // olhos fechados de contente
                riscar(tinta, u * .6f);
                r.set(x - u * 1.2f, y0 - u * .6f, x + u * 1.2f, y0 + u * 1.6f);
                c.drawArc(r, 200, 140, false, p);
            } else {
                preencher(tinta);
                if (estilo == ROBO) {
                    r.set(x + olhar - u, y0 - u, x + olhar + u, y0 + u);
                    c.drawRoundRect(r, u * .35f, u * .35f, p);
                } else {
                    c.drawCircle(x + olhar, y0, u, p);
                }
            }
            preencher(Ui.alfa(Ui.ROSA, humor == CARREGANDO ? 0xCC : 0x99));
            r.set(x + lado * u * 1.4f - u * 1.2f, y0 + u * 1.4f, x + lado * u * 1.4f + u * 1.2f, y0 + u * 2.8f);
            c.drawOval(r, p);
        }
        riscar(tinta, u * .6f);
        float by = y0 + u * 1.5f;
        traco.reset();
        if (humor == PREOCUPADO) {
            traco.moveTo(x0 - u * 1.5f, by + u);
            traco.quadTo(x0, by - u * (.6f + boca * 3), x0 + u * 1.5f, by + u);
        } else if (humor == ATENTO) {
            traco.moveTo(x0 - u, by + u * .4f);
            traco.lineTo(x0 + u, by + u * .4f);
        } else if (humor == DORMINDO) {
            traco.addCircle(x0, by + u * .5f, u * (.55f + .12f * seno(t * 1.3f)), Path.Direction.CW);
        } else {
            traco.moveTo(x0 - u * 1.5f, by - u * .1f);
            traco.quadTo(x0, by + u * (1.9f + (humor == CARREGANDO ? boca * 4 : 0)), x0 + u * 1.5f, by - u * .1f);
        }
        c.drawPath(traco, p);
        if (humor == DORMINDO) {
            for (int i = 0; i < 3; i++) {
                float v = (t * .4f + i / 3f) % 1f;
                escrever(c, "z", x0 + olhoX + u * (2.5f + 4 * v), y0 - u * (.5f + 6 * v),
                        u * (1.8f + 1.8f * v), Ui.MEDIO, a(Ui.SUAVE, seno(v * (float) Math.PI)));
            }
        }
        if (humor == PREOCUPADO) { // gotinha de suor
            float v = (t * .7f) % 1f;
            float x = x0 + olhoX + u * 3.6f, y = y0 - u * 2.5f + u * 4 * v;
            traco.reset();
            traco.moveTo(x, y - u * 1.6f);
            traco.quadTo(x + u * 1.2f, y + u * .6f, x, y + u * .8f);
            traco.quadTo(x - u * 1.2f, y + u * .6f, x, y - u * 1.6f);
            preencher(a(Ui.AZUL, 1 - v * v));
            c.drawPath(traco, p);
        }
    }

    /** Detalhes proprios de cada modelo: atras do corpo (frente = false) ou por cima. */
    private void enfeite(Canvas c, boolean frente) {
        int destaque = valido ? cor : Ui.FRACO;
        int neutro = Ui.alfa(Ui.TINTA, 0x55);
        switch (estilo) {
            case BOLHA:
                if (frente) { // bolinhas em orbita
                    for (int i = 0; i < 3; i++) {
                        float g = t * (.7f + i * .15f) + i * 2.1f;
                        preencher(a(destaque, .55f));
                        c.drawCircle(cx + s * 1.2f * cosseno(g), cy + s * 1.1f * seno(g),
                                s * (.035f + .012f * i), p);
                    }
                }
                break;
            case QUADRADINHO:
                if (!frente) { // sombra que encolhe no pulo
                    float f = t % 2.8f;
                    float h = f < .55f && humor != DORMINDO ? seno(f / .55f * (float) Math.PI) : 0;
                    preencher(Ui.alfa(Ui.TINTA, 0x16));
                    r.set(cx - s * (.7f - .2f * h), cy + s * (1.12f + .09f * h),
                            cx + s * (.7f - .2f * h), cy + s * (1.22f + .09f * h));
                    c.drawOval(r, p);
                }
                break;
            case PILHA:
                if (frente) { // sinais de + subindo
                    for (int i = 0; i < 3 && fluxo > 0; i++) {
                        float v = (t * .5f + i / 3f) % 1f;
                        float x = cx + s * (i == 1 ? 1.02f : -1.02f) + s * .08f * seno(v * 7 + i);
                        float y = cy + s * (.7f - 1.5f * v), q = s * .07f;
                        riscar(a(destaque, seno(v * (float) Math.PI)), s * .04f);
                        c.drawLine(x - q, y, x + q, y, p);
                        c.drawLine(x, y - q, x, y + q, p);
                    }
                    preencher(a(destaque, .35f + .35f * seno(t * 4)));
                    if (valido) c.drawCircle(cx, cy - s * 1.2f, s * .045f, p);
                }
                break;
            case GATINHO:
                if (!frente) { // rabo abanando
                    float bal = seno(t * (humor == DORMINDO ? .8f : 2.4f));
                    traco.reset();
                    traco.moveTo(cx + s * .55f, cy + s * .78f);
                    traco.cubicTo(cx + s * 1.30f, cy + s * 1.02f, cx + s * (1.45f + .10f * bal), cy + s * .45f,
                            cx + s * (1.22f + .22f * bal), cy + s * (.12f - .08f * bal));
                    riscar(a(destaque, .9f), s * .13f);
                    c.drawPath(traco, p);
                }
                break;
            case CORACAO:
                if (frente && valido) { // coracoezinhos subindo
                    for (int i = 0; i < 5; i++) {
                        float v = (t * (fluxo > 0 ? .55f : .28f) + i * .23f) % 1f;
                        float lado = i % 2 == 0 ? -1 : 1;
                        float x = cx + lado * s * (1.05f + .18f * seno(v * 6 + i));
                        coracaozinho(c, x, cy + s * (.75f - 1.7f * v), s * (.055f + .015f * (i % 3)),
                                a(i % 2 == 0 ? Ui.ROSA : destaque, seno(v * (float) Math.PI)));
                    }
                }
                break;
            case NUVEM:
                if (!frente) {
                    if (fluxo < 0 || humor == PREOCUPADO && fluxo <= 0) { // chovendo
                        for (int i = 0; i < 6; i++) {
                            float v = (t * .9f + i * .41f) % 1f;
                            float x = cx + s * (-.75f + .3f * i), y = cy + s * (.7f + .55f * v);
                            riscar(a(Ui.AZUL, 1 - v), s * .04f);
                            c.drawLine(x, y, x - s * .03f, y + s * .10f, p);
                        }
                    }
                    for (int i = 0; i < 2; i++) { // nuvenzinhas passando
                        float v = (t * .09f + i * .5f) % 1f;
                        float x = cx + s * (-1.5f + 3 * v), y = cy - s * (.82f - i * .3f);
                        preencher(Ui.alfa(Ui.TINTA, Math.round(0x22 * seno(v * (float) Math.PI))));
                        c.drawCircle(x, y, s * .11f, p);
                        c.drawCircle(x + s * .13f, y + s * .02f, s * .08f, p);
                        c.drawCircle(x - s * .12f, y + s * .03f, s * .07f, p);
                    }
                } else if (fluxo > 0 && t % 1.3f < .3f) { // relampago
                    raioEletrico(c, cx - s * .5f, cy + s * 1.0f, s * .2f, Ui.AMARELO);
                    raioEletrico(c, cx + s * .55f, cy + s * .98f, s * .15f, a(Ui.AMARELO, .8f));
                }
                break;
            case FANTASMA:
                if (!frente) { // bracinhos acenando e sombra
                    riscar(a(destaque, .9f), s * .14f);
                    for (int lado = -1; lado <= 1; lado += 2) {
                        float aceno = seno(t * 3 + lado) * .16f;
                        c.drawLine(cx + lado * s * .9f, cy + s * .28f,
                                cx + lado * s * 1.22f, cy + s * (.16f - aceno), p);
                    }
                    preencher(Ui.alfa(Ui.TINTA, 0x14));
                    float q = .55f - .08f * seno(t * 2);
                    r.set(cx - s * q, cy + s * 1.22f, cx + s * q, cy + s * 1.31f);
                    c.drawOval(r, p);
                }
                break;
            case CAFE:
                if (!frente) { // asa e pires
                    riscar(destaque, s * .11f);
                    r.set(cx + s * .52f, cy - s * .30f, cx + s * 1.12f, cy + s * .42f);
                    c.drawArc(r, -105, 210, false, p);
                    riscar(neutro, s * .08f);
                    c.drawLine(cx - s * .98f, cy + s * 1.16f, cx + s * .78f, cy + s * 1.16f, p);
                } else if (valido) {
                    for (int i = -1; i <= 1; i++) { // fumacinha que sobe
                        float v = (t * .45f + (i + 1) * .31f) % 1f;
                        float x = cx + s * (-.10f + i * .32f), y = cy - s * (.74f + .28f * v);
                        float fase = t * 3 + i * 1.7f;
                        traco.reset();
                        traco.moveTo(x, y);
                        traco.cubicTo(x + s * .10f * seno(fase), y - s * .12f, x - s * .10f * seno(fase),
                                y - s * .22f, x + s * .04f * seno(fase), y - s * .34f);
                        riscar(a(Ui.SUAVE, .8f * seno(v * (float) Math.PI)), s * .045f);
                        c.drawPath(traco, p);
                    }
                    if (fluxo > 0) { // cafe sendo servido
                        float fundo = limites.bottom - limites.height() * nivel / 100f;
                        float fim = Math.min(cy - s * .3f, fundo);
                        float bicoX = cx - s * .78f, bicoY = cy - s * 1.04f;
                        traco.reset();
                        traco.moveTo(bicoX, bicoY);
                        for (int i = 1; i <= 14; i++) {
                            float q = i / 14f;
                            float x = bicoX + s * .20f * Math.min(1, q * 2.5f) + s * .025f * seno(q * 14 - t * 14) * q;
                            traco.lineTo(x, bicoY + (fim - bicoY) * q);
                        }
                        riscar(a(destaque, .85f), s * (.065f + .012f * seno(t * 25)));
                        c.drawPath(traco, p);
                        c.save(); // bico do bule inclinado
                        c.rotate(28 + 3 * seno(t * 3), bicoX, bicoY);
                        preencher(neutro);
                        r.set(bicoX - s * .42f, bicoY - s * .13f, bicoX - s * .08f, bicoY + s * .10f);
                        c.drawRoundRect(r, s * .09f, s * .09f, p);
                        riscar(neutro, s * .06f);
                        c.drawLine(bicoX - s * .10f, bicoY + s * .02f, bicoX, bicoY, p);
                        c.restore();
                        for (int i = 0; i < 3; i++) {
                            float v = (t * 1.8f + i / 3f) % 1f;
                            preencher(a(destaque, 1 - v));
                            c.drawCircle(cx - s * .58f + s * .22f * (i - 1) * v,
                                    fim - s * .12f * seno(v * (float) Math.PI), s * .03f, p);
                        }
                    }
                }
                break;
            case ROBO:
                if (!frente) { // orelhas com luz e antena balancando
                    for (int lado = -1; lado <= 1; lado += 2) {
                        preencher(neutro);
                        r.set(cx + lado * s * 1.07f - s * .09f, cy - s * .12f,
                                cx + lado * s * 1.07f + s * .09f, cy + s * .42f);
                        c.drawRoundRect(r, s * .07f, s * .07f, p);
                        boolean acesa = valido && ((int) (t * 3) + (lado > 0 ? 1 : 0)) % 2 == 0;
                        preencher(acesa ? destaque : neutro);
                        c.drawCircle(cx + lado * s * 1.07f, cy + s * .15f, s * .045f, p);
                    }
                    float ponta = cx + s * .07f * seno(t * 5) * (humor == DORMINDO ? 0 : 1);
                    riscar(neutro, s * .06f);
                    c.drawLine(cx, cy - s * .80f, ponta, cy - s * 1.04f, p);
                    preencher(a(destaque, .25f));
                    c.drawCircle(ponta, cy - s * 1.06f, s * (.17f + .03f * seno(t * 6)), p);
                    preencher(destaque);
                    c.drawCircle(ponta, cy - s * 1.06f, s * .095f, p);
                } else if (valido) { // ondas de sinal
                    for (int i = 0; i < 2; i++) {
                        float v = (t * .8f + i * .5f) % 1f, q = s * (.2f + .3f * v);
                        riscar(a(destaque, 1 - v), s * .035f);
                        r.set(cx - q, cy - s * 1.06f - q, cx + q, cy - s * 1.06f + q);
                        c.drawArc(r, -35, 50, false, p);
                        c.drawArc(r, 165, 50, false, p);
                    }
                }
                break;
            case PLANETA: {
                c.save();
                c.rotate(-14, cx, cy + s * .50f);
                r.set(cx - s * 1.14f, cy + s * .27f, cx + s * 1.14f, cy + s * .73f);
                riscar(Ui.alfa(Ui.LILAS, frente ? 0xFF : 0x88), s * .065f);
                c.drawArc(r, frente ? 0 : 180, 180, false, p);
                float g = t * 1.3f; // a lua passa por tras e pela frente
                if (seno(g) >= 0 == frente) {
                    preencher(Ui.AMARELO);
                    c.drawCircle(cx + s * 1.14f * cosseno(g), cy + s * .50f + s * .23f * seno(g), s * .085f, p);
                }
                c.restore();
                if (frente) {
                    float[][] e = {{-1.02f, -.72f}, {.98f, -.86f}, {1.06f, .06f}, {-.90f, .98f}};
                    for (int i = 0; i < e.length; i++) {
                        brilhinho(c, cx + s * e[i][0], cy + s * e[i][1],
                                s * .085f * (.6f + .4f * seno(t * 3 + i * 2)), Ui.AMARELO);
                    }
                    float v = (t % 3.5f) / .8f; // estrela cadente
                    if (v < 1) {
                        float x = cx - s * 1.4f + s * .9f * v, y = cy - s * 1.1f + s * .35f * v;
                        riscar(a(Ui.AMARELO, 1 - v), s * .03f);
                        c.drawLine(x, y, x - s * .25f, y - s * .10f, p);
                    }
                }
                break;
            }
            case LAMPADA:
                if (!frente) { // fio, rosca e raios girando de leve
                    riscar(neutro, s * .085f);
                    c.drawLine(cx - s * .30f, cy + s * 1.04f, cx + s * .30f, cy + s * 1.04f, p);
                    c.drawLine(cx - s * .20f, cy + s * 1.18f, cx + s * .20f, cy + s * 1.18f, p);
                    if (valido) {
                        for (int i = 0; i < 6; i++) {
                            float brilho = .5f + .5f * seno(t * (fluxo > 0 ? 7 : 2.5f) - i * 1.05f);
                            double g = Math.toRadians(-170 + i * 32 + (i > 2 ? 0 : 0));
                            float ox = (float) Math.cos(g), oy = (float) Math.sin(g);
                            float longe = 1.26f + .10f * brilho;
                            riscar(a(Ui.AMARELO, .25f + .75f * brilho), s * .06f);
                            c.drawLine(cx + ox * s * 1.13f, cy - s * .14f + oy * s * 1.05f,
                                    cx + ox * s * longe, cy - s * .14f + oy * s * (longe - .1f), p);
                        }
                    }
                } else if (fluxo > 0) { // filamento faiscando
                    traco.reset();
                    traco.moveTo(cx - s * .28f, cy + s * .72f);
                    for (int i = 1; i <= 6; i++) {
                        traco.lineTo(cx - s * .28f + s * .56f * i / 6f,
                                cy + s * (.66f + (i % 2 == 0 ? .06f : -.06f) * seno(t * 30 + i)));
                    }
                    riscar(a(Ui.AMARELO, .9f), s * .03f);
                    c.drawPath(traco, p);
                }
                break;
            default:
                break;
        }
    }
}

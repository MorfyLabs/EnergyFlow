package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Shader;
import android.os.SystemClock;
import android.view.View;

/** Bolha com o nivel ondulando, um rostinho que muda com o estado e um anel em volta. */
final class MedidorView extends View {
    static final int DORMINDO = 0, FELIZ = 1, CARREGANDO = 2, ATENTO = 3, PREOCUPADO = 4;

    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path recorte = new Path(), onda = new Path(), traco = new Path();
    private final RectF r = new RectF();
    private final float d;
    private float alvo, nivel;
    private boolean valido;
    private int humor = DORMINDO, cor = Ui.VERDE, cor2 = Ui.AZUL;

    MedidorView(Context c) {
        super(c);
        d = getResources().getDisplayMetrics().density;
        setMinimumHeight(Math.round(210 * d));
    }

    void definir(int porcento, boolean conectado, int humorNovo, int limite) {
        valido = conectado;
        alvo = conectado ? porcento : 0;
        humor = conectado ? humorNovo : DORMINDO;
        if (conectado && porcento <= limite) {
            cor = Ui.VERMELHO;
            cor2 = Ui.ROSA;
        } else if (humor == CARREGANDO) {
            cor = Ui.AZUL;
            cor2 = Ui.LILAS;
        } else if (humor == ATENTO) {
            cor = Ui.AMARELO;
            cor2 = 0xFFFF9466;
        } else {
            cor = Ui.VERDE;
            cor2 = Ui.AZUL;
        }
        setContentDescription(conectado ? "Bateria em " + porcento + "%" : "Sem leitura");
        invalidate();
    }

    private void preencher(int c) {
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setColor(c);
    }

    private void riscar(int c, float largura) {
        p.setShader(null);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeCap(Paint.Cap.ROUND);
        p.setStrokeWidth(largura);
        p.setColor(c);
    }

    private void escrever(Canvas c, String t, float x, float y, float tamanho, int peso, int tinta) {
        preencher(tinta);
        p.setTextAlign(Paint.Align.CENTER);
        p.setTypeface(Ui.fonte(getContext(), peso));
        p.setTextSize(tamanho);
        c.drawText(t, x, y, p);
    }

    @Override
    protected void onDraw(Canvas c) {
        nivel += (alvo - nivel) * 0.12f;
        if (Math.abs(alvo - nivel) < 0.3f) nivel = alvo;
        float relogio = SystemClock.uptimeMillis() / 1000f;
        float cx = getWidth() / 2f, cy = getHeight() / 2f;
        float raio = Math.min(Math.min(getWidth(), getHeight()) / 2f - 6 * d, 150 * d);
        float dentro = raio - 17 * d;

        // anel de progresso com brilho
        r.set(cx - raio, cy - raio, cx + raio, cy + raio);
        riscar(0x17FFFFFF, 9 * d);
        c.drawOval(r, p);
        if (valido) {
            float giro = Math.max(3, 360 * nivel / 100f);
            riscar(Ui.alfa(cor, 0x26), 17 * d);
            c.drawArc(r, -90, giro, false, p);
            riscar(cor, 9 * d);
            c.drawArc(r, -90, giro, false, p);
        }

        preencher(0xCC151B38);
        c.drawCircle(cx, cy, dentro, p);

        // liquido
        c.save();
        recorte.reset();
        recorte.addCircle(cx, cy, dentro, Path.Direction.CW);
        c.clipPath(recorte);
        float topo = cy - dentro, base = cy + dentro;
        float y = base - (base - topo) * nivel / 100f;
        float altura = nivel >= 99 || nivel <= 1 ? 2 * d : 5 * d;
        for (int camada = 0; camada < 2; camada++) {
            onda.reset();
            onda.moveTo(cx - dentro, base);
            for (int i = 0; i <= 40; i++) {
                float px = cx - dentro + 2 * dentro * i / 40f;
                float fase = i / 6.5f + relogio * (camada == 0 ? 1.7f : 2.4f) + camada * 2.2f;
                onda.lineTo(px, y + altura * (float) Math.sin(fase));
            }
            onda.lineTo(cx + dentro, base);
            onda.close();
            preencher(0xFFFFFFFF);
            p.setShader(new LinearGradient(cx - dentro, y, cx + dentro, base,
                    Ui.alfa(cor, camada == 0 ? 0x55 : 0xD9), Ui.alfa(cor2, camada == 0 ? 0x55 : 0xD9),
                    Shader.TileMode.CLAMP));
            c.drawPath(onda, p);
        }
        // bolhinhas subindo enquanto carrega
        if (humor == CARREGANDO && valido) {
            for (int i = 0; i < 7; i++) {
                float v = (relogio * (0.16f + i * 0.021f) + i * 0.37f) % 1f;
                float by = base - (base - y) * v;
                float bx = cx + dentro * 0.72f * (float) Math.sin(i * 2.4f) + 3 * d * (float) Math.sin(relogio + i);
                preencher(Ui.alfa(0xFFFFFFFF, Math.round(90 * (1 - v))));
                c.drawCircle(bx, by, (2 + i % 3) * d, p);
            }
        }
        // reflexo de vidro
        riscar(0x40FFFFFF, 5 * d);
        r.set(cx - dentro * 0.82f, cy - dentro * 0.82f, cx + dentro * 0.82f, cy + dentro * 0.82f);
        c.drawArc(r, 200, 48, false, p);
        c.restore();

        // numero
        float grande = dentro * 0.54f;
        p.setShadowLayer(7 * d, 0, 2 * d, 0x66000000);
        String numero = valido ? Math.round(nivel) + "%" : "--";
        escrever(c, numero, cx, cy - dentro * 0.08f, grande, Ui.FORTE, 0xFFFFFFFF);
        rosto(c, cx, cy + dentro * 0.34f, dentro, relogio);
        p.clearShadowLayer();

        if (isShown()) postInvalidateDelayed(40);
    }

    private void rosto(Canvas c, float cx, float cy, float dentro, float relogio) {
        float olhoX = dentro * 0.24f, t = dentro * 0.052f;
        boolean piscando = relogio % 4.2f < 0.14f;
        for (int lado = -1; lado <= 1; lado += 2) {
            float x = cx + lado * olhoX;
            if (humor == DORMINDO || piscando) {
                riscar(0xFFFFFFFF, t * 0.6f);
                c.drawLine(x - t, cy, x + t, cy, p);
            } else if (humor == CARREGANDO) { // olhos fechados de contente
                riscar(0xFFFFFFFF, t * 0.6f);
                r.set(x - t * 1.2f, cy - t * 0.6f, x + t * 1.2f, cy + t * 1.6f);
                c.drawArc(r, 200, 140, false, p);
            } else {
                preencher(0xFFFFFFFF);
                c.drawCircle(x, cy, t, p);
            }
            preencher(Ui.alfa(Ui.ROSA, 0x99));
            r.set(x + lado * t * 1.4f - t * 1.2f, cy + t * 1.4f, x + lado * t * 1.4f + t * 1.2f, cy + t * 2.8f);
            c.drawOval(r, p);
        }
        riscar(0xFFFFFFFF, t * 0.6f);
        float by = cy + t * 1.5f;
        traco.reset();
        if (humor == PREOCUPADO) {
            traco.moveTo(cx - t * 1.5f, by + t);
            traco.quadTo(cx, by - t * 0.6f, cx + t * 1.5f, by + t);
        } else if (humor == ATENTO) {
            traco.moveTo(cx - t, by + t * 0.4f);
            traco.lineTo(cx + t, by + t * 0.4f);
        } else if (humor == DORMINDO) {
            traco.addCircle(cx, by + t * 0.5f, t * 0.55f, Path.Direction.CW);
        } else {
            traco.moveTo(cx - t * 1.5f, by - t * 0.1f);
            traco.quadTo(cx, by + t * 1.9f, cx + t * 1.5f, by - t * 0.1f);
        }
        c.drawPath(traco, p);
        if (humor == DORMINDO) {
            escrever(c, "z z", cx + olhoX + t * 4, cy - t * 1.6f, t * 2.4f, Ui.MEDIO, Ui.SUAVE);
        }
    }
}

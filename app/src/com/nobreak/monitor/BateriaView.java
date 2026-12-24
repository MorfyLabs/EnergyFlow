package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.os.SystemClock;
import android.view.View;

/** Medidor em forma de bateria, com o nivel ondulando. */
final class BateriaView extends View {
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path recorte = new Path(), onda = new Path();
    private final float d;
    private float alvo, nivel;
    private boolean valido;

    BateriaView(Context c) {
        super(c);
        d = getResources().getDisplayMetrics().density;
    }

    void definir(int porcento, boolean conectado) {
        valido = conectado;
        alvo = conectado ? porcento : 0;
        setContentDescription(conectado ? "Bateria em " + porcento + "%" : "Sem leitura");
        invalidate();
    }

    @Override
    protected void onDraw(Canvas c) {
        nivel += (alvo - nivel) * 0.08f;
        float largura = Math.min(getWidth() * 0.58f, 190 * d);
        float x = (getWidth() - largura) / 2, topo = 18 * d, base = getHeight() - 8 * d;
        RectF corpo = new RectF(x, topo, x + largura, base);
        float raio = 30 * d;

        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setColor(0x55FFFFFF);
        c.drawRoundRect(new RectF(getWidth() / 2f - 28 * d, 4 * d,
                getWidth() / 2f + 28 * d, topo + 6 * d), 8 * d, 8 * d, p);
        p.setColor(0x22FFFFFF);
        c.drawRoundRect(corpo, raio, raio, p);

        int c1 = nivel > 45 ? 0xFF00E5A8 : nivel > 20 ? 0xFFFFC14D : 0xFFFF5C7A;
        int c2 = nivel > 45 ? 0xFF00B8FF : nivel > 20 ? 0xFFFF7A45 : 0xFFFF2E88;

        c.save();
        recorte.reset();
        recorte.addRoundRect(corpo, raio, raio, Path.Direction.CW);
        c.clipPath(recorte);
        float y = base - (base - topo) * nivel / 100f;
        float fase = SystemClock.uptimeMillis() / 450f;
        for (int camada = 0; camada < 2; camada++) {
            onda.reset();
            onda.moveTo(x, base);
            for (int i = 0; i <= 40; i++) {
                float px = x + largura * i / 40f;
                onda.lineTo(px, y + 5 * d * (float) Math.sin(i / 6.0 + fase + camada * 2));
            }
            onda.lineTo(x + largura, base);
            onda.close();
            p.setShader(new LinearGradient(x, y, x + largura, base, c1, c2, Shader.TileMode.CLAMP));
            p.setAlpha(camada == 0 ? 110 : 220);
            c.drawPath(onda, p);
        }
        c.restore();

        p.setShader(null);
        p.setAlpha(255);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(3 * d);
        p.setColor(0x99FFFFFF);
        c.drawRoundRect(corpo, raio, raio, p);

        p.setStyle(Paint.Style.FILL);
        p.setColor(0xFFFFFFFF);
        p.setTextAlign(Paint.Align.CENTER);
        p.setTypeface(Typeface.create("sans-serif-light", Typeface.NORMAL));
        p.setTextSize(56 * d);
        p.setShadowLayer(8 * d, 0, 2 * d, 0xAA000000);
        c.drawText(valido ? Math.round(nivel) + "%" : "--", getWidth() / 2f,
                (topo + base) / 2 + 20 * d, p);
        p.clearShadowLayer();
        postInvalidateDelayed(40);
    }
}

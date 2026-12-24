package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.Shader;
import android.os.SystemClock;
import android.view.View;

/** Fundo: tres luzes suaves que passeiam bem devagar e algumas estrelinhas. */
final class AuroraView extends View {
    private final int[] cores = {Ui.VERDE, Ui.LILAS, Ui.AZUL};
    private final float[][] lugares = {{0.05f, 0.08f}, {1f, 0.34f}, {0.2f, 0.92f}};
    private final Paint[] tintas = new Paint[3];
    private final Paint estrela = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Shader[] luzes = new Shader[3];
    private final Matrix m = new Matrix();

    AuroraView(Context c) {
        super(c);
        for (int i = 0; i < 3; i++) {
            luzes[i] = new RadialGradient(0, 0, 1,
                    new int[]{Ui.alfa(cores[i], Ui.claro ? 0x2E : 0x3D), Ui.alfa(cores[i], 0)},
                    null, Shader.TileMode.CLAMP);
            tintas[i] = new Paint(Paint.ANTI_ALIAS_FLAG);
            tintas[i].setShader(luzes[i]);
            tintas[i].setDither(true);
        }
    }

    @Override
    protected void onDraw(Canvas c) {
        float w = getWidth(), h = getHeight(), d = getResources().getDisplayMetrics().density;
        c.drawColor(Ui.FUNDO);
        float t = SystemClock.uptimeMillis() / 9000f;
        float r = Math.max(w, h) * 0.45f;
        for (int i = 0; i < 3; i++) {
            m.setScale(r, r);
            m.postTranslate(w * lugares[i][0] + w * 0.12f * (float) Math.sin(t + i * 2),
                    h * lugares[i][1] + h * 0.04f * (float) Math.cos(t * 0.8f + i));
            luzes[i].setLocalMatrix(m);
            c.drawRect(0, 0, w, h, tintas[i]);
        }
        for (int i = 0; i < 18; i++) {
            float x = w * ((i * 0.618f + 0.11f) % 1f), y = h * ((i * 0.377f + 0.05f) % 1f);
            estrela.setColor(Ui.alfa(0xFFFFFFFF, 25 + (int) (30 * (1 + Math.sin(t * 9 + i * 3)))));
            c.drawCircle(x, y, (i % 3 == 0 ? 1.6f : 1f) * d, estrela);
        }
        postInvalidateDelayed(60);
    }
}

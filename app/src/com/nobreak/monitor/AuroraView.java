package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.Shader;
import android.os.SystemClock;
import android.view.View;

/** Fundo animado: manchas de luz que se movem devagar, como uma aurora. */
final class AuroraView extends View {
    private final int[] cores = {0xFF00E5A8, 0xFF7C4DFF, 0xFF00B8FF, 0xFFFF4FD8};
    private final Paint[] tintas = new Paint[4];
    private final Shader[] luzes = new Shader[4];
    private final Matrix m = new Matrix();

    AuroraView(Context c) {
        super(c);
        for (int i = 0; i < 4; i++) {
            luzes[i] = new RadialGradient(0, 0, 1,
                    new int[]{cores[i] & 0x00FFFFFF | 0x80000000, cores[i] & 0x00FFFFFF},
                    null, Shader.TileMode.CLAMP);
            tintas[i] = new Paint(Paint.ANTI_ALIAS_FLAG);
            tintas[i].setShader(luzes[i]);
            tintas[i].setDither(true);
        }
    }

    @Override
    protected void onDraw(Canvas c) {
        float w = getWidth(), h = getHeight();
        c.drawColor(0xFF070B1A);
        float t = SystemClock.uptimeMillis() / 4000f;
        for (int i = 0; i < 4; i++) {
            float x = w * (0.5f + 0.45f * (float) Math.sin(t * (0.5f + i * 0.13f) + i * 1.7f));
            float y = h * (0.12f + i * 0.24f + 0.08f * (float) Math.cos(t * 0.7f + i));
            float r = Math.max(w, h) * 0.42f;
            m.setScale(r, r * 0.7f);
            m.postTranslate(x, y);
            luzes[i].setLocalMatrix(m);
            c.drawRect(0, 0, w, h, tintas[i]);
        }
        postInvalidateDelayed(50);
    }
}

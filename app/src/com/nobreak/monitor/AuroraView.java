package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.Rect;
import android.graphics.Shader;
import android.view.View;

/**
 * Fundo: tres luzes suaves e algumas estrelinhas. E pintado uma vez numa imagem pequena e so
 * esticado na tela, para nao gastar o celular enquanto o mascote se mexe.
 */
final class AuroraView extends View {
    private final int[] cores = {Ui.VERDE, Ui.LILAS, Ui.AZUL};
    private final float[][] lugares = {{0.05f, 0.08f}, {1f, 0.34f}, {0.2f, 0.92f}};
    private final Paint tinta = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final Rect tudo = new Rect();
    private Bitmap imagem;

    AuroraView(Context c) {
        super(c);
    }

    @Override
    protected void onSizeChanged(int w, int h, int antigoW, int antigoH) {
        if (w <= 0 || h <= 0) return;
        float e = 0.5f, d = getResources().getDisplayMetrics().density * e;
        float lw = w * e, lh = h * e;
        imagem = Bitmap.createBitmap(Math.max(1, (int) lw), Math.max(1, (int) lh),
                Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(imagem);
        c.drawColor(Ui.FUNDO);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        p.setDither(true);
        float r = Math.max(lw, lh) * 0.45f;
        for (int i = 0; i < 3; i++) {
            p.setShader(new RadialGradient(lw * lugares[i][0], lh * lugares[i][1], r,
                    Ui.alfa(cores[i], Ui.claro ? 0x2E : 0x3D), Ui.alfa(cores[i], 0),
                    Shader.TileMode.CLAMP));
            c.drawRect(0, 0, lw, lh, p);
        }
        p.setShader(null);
        for (int i = 0; i < 18; i++) {
            p.setColor(Ui.alfa(0xFFFFFFFF, 35 + i * 3));
            c.drawCircle(lw * ((i * 0.618f + 0.11f) % 1f), lh * ((i * 0.377f + 0.05f) % 1f),
                    (i % 3 == 0 ? 1.6f : 1f) * d, p);
        }
    }

    @Override
    protected void onDraw(Canvas c) {
        if (imagem == null) return;
        tudo.set(0, 0, getWidth(), getHeight());
        c.drawBitmap(imagem, null, tudo, tinta);
    }
}

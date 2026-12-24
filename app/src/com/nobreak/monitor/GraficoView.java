package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Shader;
import android.view.View;

import java.util.Locale;

/** Tensao do pack na ultima hora. */
final class GraficoView extends View {
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path linha = new Path();
    private final float d;

    GraficoView(Context c) {
        super(c);
        d = getResources().getDisplayMetrics().density;
    }

    @Override
    protected void onDraw(Canvas c) {
        float w = getWidth(), h = getHeight();
        int n = Nucleo.historico.size();
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setTextSize(12 * d);
        p.setColor(0xAAFFFFFF);
        if (n < 2) {
            p.setTextAlign(Paint.Align.CENTER);
            c.drawText("Juntando leituras...", w / 2, h / 2, p);
            return;
        }
        float min = 99, max = 0;
        for (Nucleo.Ponto q : Nucleo.historico) {
            min = Math.min(min, q.volts);
            max = Math.max(max, q.volts);
        }
        min -= 0.1f;
        max += 0.1f;
        long t0 = Nucleo.historico.get(0).quando;
        long dur = Math.max(1, Nucleo.historico.get(n - 1).quando - t0);

        linha.reset();
        for (int i = 0; i < n; i++) {
            Nucleo.Ponto q = Nucleo.historico.get(i);
            float x = w * (q.quando - t0) / dur;
            float y = 16 * d + (h - 32 * d) * (max - q.volts) / (max - min);
            if (i == 0) linha.moveTo(x, y);
            else linha.lineTo(x, y);
        }
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(3 * d);
        p.setShader(new LinearGradient(0, 0, w, 0, 0xFF00E5A8, 0xFF7C4DFF, Shader.TileMode.CLAMP));
        p.setColor(0xFFFFFFFF);
        c.drawPath(linha, p);

        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setColor(0xAAFFFFFF);
        p.setTextAlign(Paint.Align.LEFT);
        c.drawText(String.format(Locale.getDefault(), "%.2f V", max), 0, 12 * d, p);
        c.drawText(String.format(Locale.getDefault(), "%.2f V", min), 0, h - 2 * d, p);
        p.setTextAlign(Paint.Align.RIGHT);
        c.drawText(dur / 60000 + " min", w, h - 2 * d, p);
    }
}

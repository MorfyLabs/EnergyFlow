package com.nobreak.monitor;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
import android.view.GestureDetector;
import android.view.MotionEvent;
import android.view.View;

import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

/** Resumo por dia: barra da minima a maxima, traco na media e numero de quedas. */
final class DiasView extends View {
    static final class Dia {
        long inicio, fim, naBateria;
        boolean temDados;
        int min, med, max, quedas;
    }

    interface AoTocar { void dia(Dia d); }

    private final float d;
    private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Locale l = Locale.getDefault();
    private final GestureDetector toque;
    private List<Dia> dias = new ArrayList<>();
    private int total = 7;
    private Dia escolhido;
    private AoTocar aoTocar;

    DiasView(Context c) {
        super(c);
        d = getResources().getDisplayMetrics().density;
        p.setTypeface(Ui.fonte(c, Ui.NORMAL));
        setContentDescription("Resumo por dia");
        toque = new GestureDetector(c, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onDown(MotionEvent e) {
                return true;
            }

            @Override
            public boolean onSingleTapUp(MotionEvent e) {
                if (dias.isEmpty()) return true;
                int i = (int) (e.getX() / ((float) getWidth() / dias.size()));
                escolhido = dias.get(Math.max(0, Math.min(dias.size() - 1, i)));
                invalidate();
                if (aoTocar != null) aoTocar.dia(escolhido);
                return true;
            }
        });
    }

    void aoTocar(AoTocar a) {
        aoTocar = a;
    }

    int total() {
        return total;
    }

    void definirTotal(int quantos) {
        total = quantos;
        escolhido = null;
        carregar();
    }

    void carregar() {
        final int quantos = total;
        final long fuso = TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 1000;
        Nucleo.DADOS.execute(() -> {
            Calendar c = Calendar.getInstance();
            c.set(Calendar.HOUR_OF_DAY, 0);
            c.set(Calendar.MINUTE, 0);
            c.set(Calendar.SECOND, 0);
            c.set(Calendar.MILLISECOND, 0);
            c.add(Calendar.DAY_OF_MONTH, 1 - quantos);
            final List<Dia> r = new ArrayList<>();
            for (int i = 0; i < quantos; i++) {
                Dia dia = new Dia();
                dia.inicio = c.getTimeInMillis() / 1000;
                c.add(Calendar.DAY_OF_MONTH, 1);
                dia.fim = c.getTimeInMillis() / 1000;
                r.add(dia);
            }
            long de = r.get(0).inicio;
            for (Banco.Ponto q : Nucleo.banco.agrupado(de, Nucleo.agora() + 120, Eixo.DIA, fuso)) {
                for (Dia dia : r) {
                    if (q.t >= dia.inicio - Eixo.HORA * 2 && q.t < dia.fim - Eixo.HORA * 2) {
                        dia.temDados = true;
                        dia.min = q.min;
                        dia.med = q.med;
                        dia.max = q.max;
                    }
                }
            }
            List<Evento> eventos = Nucleo.banco.eventosDesde(de - 2 * Eixo.DIA);
            List<long[]> bateria = Evento.naBateria(eventos, Nucleo.agora(), Nucleo.naBateria());
            for (Dia dia : r) {
                dia.quedas = Evento.quedas(eventos, dia.inicio, dia.fim);
                dia.naBateria = Evento.somar(bateria, dia.inicio, dia.fim);
            }
            Nucleo.UI.post(() -> {
                if (quantos != total) return;
                dias = r;
                invalidate();
            });
        });
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        toque.onTouchEvent(e);
        return true;
    }

    @Override
    protected void onDraw(Canvas c) {
        float w = getWidth(), h = getHeight();
        float topo = 18 * d, base = h - 18 * d;
        int min = Integer.MAX_VALUE, max = Integer.MIN_VALUE;
        for (Dia dia : dias) {
            if (!dia.temDados) continue;
            min = Math.min(min, dia.min);
            max = Math.max(max, dia.max);
        }
        p.setShader(null);
        p.setStyle(Paint.Style.FILL);
        p.setTextAlign(Paint.Align.CENTER);
        if (min > max) {
            p.setTextSize(13 * d);
            p.setColor(Ui.alfa(Ui.TINTA, 0xAA));
            c.drawText("Ainda sem dados", w / 2, h / 2, p);
            return;
        }
        min -= 100;
        max += 100;
        float passo = w / dias.size();
        float barra = Math.min(passo * 0.55f, 18 * d);
        SimpleDateFormat nome = new SimpleDateFormat(dias.size() <= 7 ? "EEE" : "d", l);
        for (int i = 0; i < dias.size(); i++) {
            Dia dia = dias.get(i);
            float x = passo * (i + 0.5f);
            p.setShader(null);
            if (dia == escolhido) {
                p.setColor(Ui.alfa(Ui.TINTA, 0x33));
                c.drawRoundRect(new RectF(passo * i, 0, passo * (i + 1), h), 6 * d, 6 * d, p);
            }
            if (dia.temDados) {
                float yMax = base - (base - topo) * (dia.max - min) / (max - min);
                float yMin = base - (base - topo) * (dia.min - min) / (max - min);
                float yMed = base - (base - topo) * (dia.med - min) / (max - min);
                p.setColor(Ui.alfa(Ui.TINTA, 0xFF));
                p.setShader(new LinearGradient(0, yMax, 0, Math.max(yMin, yMax + 1),
                        Ui.VERDE, Ui.LILAS, Shader.TileMode.CLAMP));
                c.drawRoundRect(new RectF(x - barra / 2, yMax - 3 * d, x + barra / 2, yMin + 3 * d),
                        barra / 2, barra / 2, p);
                p.setShader(null);
                p.setColor(Ui.alfa(Ui.TINTA, 0xFF));
                c.drawRect(x - barra / 2, yMed - d, x + barra / 2, yMed + d, p);
            }
            p.setShader(null);
            p.setTextSize(10 * d);
            if (dia.quedas > 0) {
                p.setColor(Ui.VERMELHO);
                c.drawText("\u26a1" + dia.quedas, x, 12 * d, p);
            }
            if (dias.size() <= 7 || (dias.size() - 1 - i) % 5 == 0) {
                p.setColor(Ui.alfa(Ui.TINTA, 0xAA));
                c.drawText(nome.format(new Date(dia.inicio * 1000)), x, h - 4 * d, p);
            }
        }
    }
}

package com.nobreak.monitor;

import android.content.Context;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Pecas visuais repetidas nas telas: textos, cartoes de vidro, botoes e filtros. */
final class Ui {
    static final int BRANCO = 0xFFFFFFFF, SUAVE = 0x99FFFFFF, VERDE = 0xFF00E5A8;

    private final Context c;
    private final float d;

    Ui(Context c) {
        this.c = c;
        d = c.getResources().getDisplayMetrics().density;
    }

    int dp(int v) {
        return (int) (v * d);
    }

    LinearLayout coluna() {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    TextView texto(LinearLayout pai, int tamanho, int cor, String t) {
        TextView v = new TextView(c);
        v.setTextSize(tamanho);
        v.setTextColor(cor);
        v.setGravity(Gravity.CENTER);
        v.setText(t);
        pai.addView(v, new LinearLayout.LayoutParams(-1, -2));
        return v;
    }

    /** Titulo pequeno de um cartao. */
    TextView rotulo(LinearLayout pai, String t) {
        TextView v = texto(pai, 11, SUAVE, t);
        v.setLetterSpacing(0.08f);
        return v;
    }

    LinearLayout.LayoutParams margem() {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.setMargins(dp(5), dp(5), dp(5), dp(5));
        return p;
    }

    /** Cartao com efeito de vidro. */
    LinearLayout caixa(LinearLayout pai) {
        LinearLayout l = coluna();
        l.setPadding(dp(14), dp(12), dp(14), dp(12));
        GradientDrawable g = new GradientDrawable(GradientDrawable.Orientation.TL_BR,
                new int[]{0x33FFFFFF, 0x14FFFFFF});
        g.setCornerRadius(dp(22));
        g.setStroke(dp(1), 0x44FFFFFF);
        l.setBackground(g);
        if (pai != null) pai.addView(l, margem());
        return l;
    }

    LinearLayout linha(LinearLayout pai) {
        LinearLayout l = new LinearLayout(c);
        pai.addView(l, new LinearLayout.LayoutParams(-1, -2));
        return l;
    }

    /** Cartao com titulo e um valor grande, dividindo a linha com outros. */
    TextView cartao(LinearLayout linha, String titulo) {
        LinearLayout l = caixa(null);
        rotulo(l, titulo);
        TextView valor = texto(l, 20, BRANCO, "--");
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, 1);
        p.setMargins(dp(5), dp(5), dp(5), dp(5));
        linha.addView(l, p);
        return valor;
    }

    TextView botao(LinearLayout pai, String t, View.OnClickListener acao) {
        TextView b = texto(pai, 15, BRANCO, t);
        b.setPadding(0, dp(14), 0, dp(14));
        GradientDrawable g = new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT,
                new int[]{0xCC00A884, 0xCC5B35D5});
        g.setCornerRadius(dp(26));
        b.setBackground(g);
        b.setClickable(true);
        b.setFocusable(true);
        b.setOnClickListener(acao);
        b.setLayoutParams(margem());
        return b;
    }

    /** Botao pequeno que pode ficar marcado. */
    TextView filtro(LinearLayout linha, String t, View.OnClickListener acao) {
        TextView b = new TextView(c);
        b.setText(t);
        b.setTextSize(13);
        b.setTextColor(BRANCO);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(2), dp(9), dp(2), dp(9));
        b.setClickable(true);
        b.setFocusable(true);
        b.setOnClickListener(acao);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -2, 1);
        p.setMargins(dp(3), dp(3), dp(3), dp(3));
        linha.addView(b, p);
        marcar(b, false);
        return b;
    }

    void marcar(TextView b, boolean sim) {
        GradientDrawable g = new GradientDrawable();
        g.setCornerRadius(dp(18));
        g.setColor(sim ? 0xCC00A884 : 0x22FFFFFF);
        g.setStroke(dp(1), sim ? VERDE : 0x33FFFFFF);
        b.setBackground(g);
        b.setSelected(sim);
    }
}

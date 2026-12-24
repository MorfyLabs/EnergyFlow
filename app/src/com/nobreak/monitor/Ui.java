package com.nobreak.monitor;

import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.Switch;
import android.widget.TextView;

/** Cores, fontes e pecas visuais repetidas nas telas. */
final class Ui {
    static final int CLARO = 0, ESCURO = 1, AUTOMATICO = 2;

    static boolean claro;
    /** Cores do tema atual. TINTA e o tom usado em linhas e fundos translucidos. */
    static int FUNDO, BRANCO, SUAVE, FRACO, CARTAO, BORDA, VERDE, AZUL, AMARELO, VERMELHO,
            LILAS, ROSA, TINTA;

    static {
        tema(false);
    }

    /** BRANCO e a cor do texto principal: escura no tema claro. */
    static void tema(boolean c) {
        claro = c;
        FUNDO = c ? 0xFFF4F5FD : 0xFF0B0F22;
        BRANCO = c ? 0xFF1C2244 : 0xFFF4F6FF;
        SUAVE = c ? 0xFF59628B : 0xFF9AA3C7;
        FRACO = c ? 0xFF7C84AA : 0xFF6A7399;
        CARTAO = c ? 0xE6FFFFFF : 0xB3171E3D;
        BORDA = c ? 0x172A3577 : 0x1FFFFFFF;
        VERDE = c ? 0xFF10B57E : 0xFF35E0A1;
        AZUL = c ? 0xFF1E9BEA : 0xFF52C7FF;
        AMARELO = c ? 0xFFE9940F : 0xFFFFC566;
        VERMELHO = c ? 0xFFE94A6F : 0xFFFF6F8B;
        LILAS = c ? 0xFF7E68F2 : 0xFFA594FF;
        ROSA = c ? 0xFFEA6CB2 : 0xFFFF9BD2;
        TINTA = c ? 0xFF263066 : 0xFFFFFFFF;
    }

    static final int LEVE = 0, NORMAL = 1, MEDIO = 2, FORTE = 3;

    private static final String[] ARQUIVOS = {"leve", "normal", "medio", "forte"};
    private static final Typeface[] FONTES = new Typeface[4];

    private final Context c;
    private final float d;

    Ui(Context c) {
        this.c = c;
        d = c.getResources().getDisplayMetrics().density;
    }

    static Typeface fonte(Context c, int peso) {
        if (FONTES[peso] == null) {
            try {
                FONTES[peso] = Typeface.createFromAsset(c.getAssets(),
                        "fontes/outfit_" + ARQUIVOS[peso] + ".ttf");
            } catch (RuntimeException e) {
                FONTES[peso] = Typeface.DEFAULT;
            }
        }
        return FONTES[peso];
    }

    /** A mesma cor com outra transparencia (0 a 255). */
    static int alfa(int cor, int a) {
        return (cor & 0x00FFFFFF) | (a << 24);
    }

    int dp(float v) {
        return Math.round(v * d);
    }

    LinearLayout coluna() {
        LinearLayout l = new LinearLayout(c);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    TextView solto(float tamanho, int cor, int peso, String t) {
        TextView v = new TextView(c);
        v.setTextSize(tamanho);
        v.setTextColor(cor);
        v.setTypeface(fonte(c, peso));
        v.setIncludeFontPadding(false);
        v.setText(t);
        return v;
    }

    TextView texto(LinearLayout pai, float tamanho, int cor, int peso, String t) {
        TextView v = solto(tamanho, cor, peso, t);
        v.setLineSpacing(dp(2), 1);
        pai.addView(v, new LinearLayout.LayoutParams(-1, -2));
        return v;
    }

    /** Titulo pequeno de um cartao. */
    TextView rotulo(LinearLayout pai, String t) {
        TextView v = texto(pai, 12, SUAVE, MEDIO, t);
        v.setPadding(0, 0, 0, dp(6));
        return v;
    }

    GradientDrawable forma(int cor, float raio, int borda) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(cor);
        g.setCornerRadius(dp(raio));
        if (borda != 0) g.setStroke(dp(1), borda);
        return g;
    }

    /** Fundo que acende de leve quando tocado. */
    Drawable toque(Drawable fundo, float raio) {
        return new RippleDrawable(ColorStateList.valueOf(Ui.alfa(Ui.TINTA, 0x33)), fundo,
                forma(Ui.alfa(Ui.TINTA, 0xFF), raio, 0));
    }

    LinearLayout.LayoutParams margem() {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.setMargins(dp(4), dp(4), dp(4), dp(4));
        return p;
    }

    /** Cartao arredondado. */
    LinearLayout caixa(LinearLayout pai) {
        LinearLayout l = coluna();
        l.setPadding(dp(16), dp(14), dp(16), dp(14));
        l.setBackground(forma(CARTAO, 22, BORDA));
        if (pai != null) pai.addView(l, margem());
        return l;
    }

    LinearLayout linha(LinearLayout pai) {
        LinearLayout l = new LinearLayout(c);
        pai.addView(l, new LinearLayout.LayoutParams(-1, -2));
        return l;
    }

    /** Cartao pequeno: bolinha colorida com o nome e um valor embaixo. */
    TextView cartao(LinearLayout linha, String titulo, int cor) {
        LinearLayout l = caixa(null);
        l.setPadding(dp(12), dp(10), dp(8), dp(10));
        TextView r = texto(l, 11, SUAVE, NORMAL, titulo);
        GradientDrawable bola = forma(cor, 4, 0);
        bola.setSize(dp(7), dp(7));
        r.setCompoundDrawablesWithIntrinsicBounds(bola, null, null, null);
        r.setCompoundDrawablePadding(dp(5));
        r.setSingleLine(true);
        TextView valor = texto(l, 18, BRANCO, MEDIO, "--");
        valor.setPadding(0, dp(4), 0, 0);
        valor.setSingleLine(true);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, 1);
        p.setMargins(dp(4), dp(4), dp(4), dp(4));
        linha.addView(l, p);
        return valor;
    }

    /** Botao grande; o secundario e discreto. */
    TextView botao(LinearLayout pai, String t, boolean principal, View.OnClickListener acao) {
        TextView b = solto(15, principal ? FUNDO : BRANCO, FORTE, t);
        b.setGravity(Gravity.CENTER);
        b.setPadding(dp(12), dp(14), dp(12), dp(14));
        GradientDrawable g;
        if (principal) {
            g = new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT, new int[]{VERDE, AZUL});
            g.setCornerRadius(dp(18));
        } else {
            g = forma(Ui.alfa(Ui.TINTA, 0x14), 18, BORDA);
        }
        b.setBackground(toque(g, 18));
        b.setClickable(true);
        b.setFocusable(true);
        b.setOnClickListener(acao);
        pai.addView(b, margem());
        return b;
    }

    /** Trilho onde ficam as opcoes de um filtro. */
    LinearLayout trilho(LinearLayout pai) {
        LinearLayout l = new LinearLayout(c);
        l.setPadding(dp(3), dp(3), dp(3), dp(3));
        l.setBackground(forma(CARTAO, 18, BORDA));
        pai.addView(l, margem());
        return l;
    }

    /** Opcao de um filtro, que pode ficar marcada. */
    TextView filtro(LinearLayout linha, String t, View.OnClickListener acao) {
        TextView b = solto(13, SUAVE, MEDIO, t);
        b.setGravity(Gravity.CENTER);
        b.setSingleLine(true);
        b.setPadding(dp(2), dp(9), dp(2), dp(9));
        b.setClickable(true);
        b.setFocusable(true);
        b.setOnClickListener(acao);
        linha.addView(b, new LinearLayout.LayoutParams(0, -2, 1));
        marcar(b, false);
        return b;
    }

    void marcar(TextView b, boolean sim) {
        b.setTextColor(sim ? FUNDO : SUAVE);
        b.setBackground(toque(forma(sim ? VERDE : 0, 15, 0), 15));
        b.setSelected(sim);
    }

    private GradientDrawable peca(int cor, int largura, int altura) {
        GradientDrawable g = forma(cor, altura / 2f, 0);
        g.setSize(dp(largura), dp(altura));
        return g;
    }

    Switch chave(LinearLayout pai, String nome, boolean marcada) {
        Switch s = new Switch(c);
        s.setText(nome);
        s.setTextColor(BRANCO);
        s.setTextSize(15);
        s.setTypeface(fonte(c, NORMAL));

        StateListDrawable trilho = new StateListDrawable();
        trilho.addState(new int[]{android.R.attr.state_checked}, peca(VERDE, 46, 26));
        trilho.addState(new int[]{}, peca(Ui.alfa(Ui.TINTA, 0x2E), 46, 26));
        GradientDrawable bola = peca(0xFFFFFFFF, 26, 26);
        bola.setStroke(dp(3), 0x00000000);
        s.setTrackDrawable(trilho);
        s.setThumbDrawable(bola);
        s.setBackground(null);
        s.setSwitchMinWidth(dp(48));
        s.setChecked(marcada);
        s.setPadding(0, dp(8), 0, dp(8));
        pai.addView(s, new LinearLayout.LayoutParams(-1, -2));
        return s;
    }
}

package com.nobreak.monitor;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.util.Locale;

public class MainActivity extends Activity implements Nucleo.Ouvinte {
    private float d;
    private BateriaView bateria;
    private Switch chave;
    private GraficoView grafico;
    private TextView estado, volts, celula, autonomia, tendencia, saude, ligado, baseAutonomia, status, detalhe;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        Nucleo.iniciar(this);
        d = getResources().getDisplayMetrics().density;
        getWindow().setStatusBarColor(0xFF070B1A);
        getWindow().setNavigationBarColor(0xFF070B1A);

        LinearLayout tela = new LinearLayout(this);
        tela.setOrientation(LinearLayout.VERTICAL);
        tela.setPadding(dp(18), dp(20), dp(18), dp(24));

        TextView titulo = texto(tela, 28, 0xFFFFFFFF, "Nobreak");
        titulo.setTypeface(Typeface.create("sans-serif-light", Typeface.NORMAL));
        estado = texto(tela, 14, 0xBBFFFFFF, "Conectando...");

        bateria = new BateriaView(this);
        tela.addView(bateria, new LinearLayout.LayoutParams(-1, dp(300)));

        LinearLayout quadro = caixa();
        status = texto(quadro, 26, 0xFFFFFFFF, "--");
        detalhe = texto(quadro, 13, 0x99FFFFFF, "");
        tela.addView(quadro, margem(-1));

        LinearLayout l1 = linha(tela);
        volts = cartao(l1, "TENS\u00c3O DO PACK");
        celula = cartao(l1, "M\u00c9DIA POR C\u00c9LULA");
        LinearLayout l2 = linha(tela);
        autonomia = cartao(l2, "AUTONOMIA ESTIMADA");
        tendencia = cartao(l2, "ENERGIA (ESTIMADA)");
        LinearLayout l3 = linha(tela);
        saude = cartao(l3, "N\u00cdVEL");
        ligado = cartao(l3, "ESP32 LIGADO H\u00c1");
        baseAutonomia = texto(tela, 12, 0x99FFFFFF, "");

        LinearLayout historico = caixa();
        texto(historico, 12, 0x99FFFFFF, "HIST\u00d3RICO DE TENS\u00c3O");
        grafico = new GraficoView(this);
        historico.addView(grafico, new LinearLayout.LayoutParams(-1, dp(150)));
        tela.addView(historico, margem(-1));

        LinearLayout alerta = caixa();
        chave = new Switch(this);
        chave.setText("Alertas em segundo plano");
        chave.setTextColor(0xFFFFFFFF);
        chave.setTextSize(16);
        chave.setChecked(Nucleo.prefs.getBoolean("vigiar", false));
        chave.setOnCheckedChangeListener((v, sim) -> {
            Nucleo.prefs.edit().putBoolean("vigiar", sim).apply();
            vigiar(sim);
        });
        alerta.addView(chave, new LinearLayout.LayoutParams(-1, -2));
        texto(alerta, 12, 0x99FFFFFF,
                "Avisa bateria baixa, falta e volta de energia, carga completa e perda de sinal. Gasta um pouco mais de bateria do celular.");
        tela.addView(alerta, margem(-1));

        botao(tela, "Configura\u00e7\u00f5es", v -> configurar());

        ScrollView rolagem = new ScrollView(this);
        rolagem.addView(tela);
        FrameLayout raiz = new FrameLayout(this);
        raiz.addView(new AuroraView(this));
        raiz.addView(rolagem);
        if (Build.VERSION.SDK_INT >= 30) {
            raiz.setOnApplyWindowInsetsListener((v, i) -> {
                android.graphics.Insets s = i.getInsets(WindowInsets.Type.systemBars());
                rolagem.setPadding(s.left, s.top, s.right, s.bottom);
                return i;
            });
        }
        setContentView(raiz);
        if (Nucleo.prefs.getBoolean("vigiar", false)) vigiar(true);
    }

    private int dp(int v) {
        return (int) (v * d);
    }

    private TextView texto(LinearLayout pai, int tamanho, int cor, String t) {
        TextView v = new TextView(this);
        v.setTextSize(tamanho);
        v.setTextColor(cor);
        v.setGravity(Gravity.CENTER);
        v.setText(t);
        pai.addView(v, new LinearLayout.LayoutParams(-1, -2));
        return v;
    }

    // Cartao com efeito de vidro
    private GradientDrawable vidro() {
        GradientDrawable g = new GradientDrawable(GradientDrawable.Orientation.TL_BR,
                new int[]{0x33FFFFFF, 0x14FFFFFF});
        g.setCornerRadius(dp(22));
        g.setStroke(dp(1), 0x44FFFFFF);
        return g;
    }

    private LinearLayout caixa() {
        LinearLayout c = new LinearLayout(this);
        c.setOrientation(LinearLayout.VERTICAL);
        c.setPadding(dp(16), dp(14), dp(16), dp(14));
        c.setBackground(vidro());
        return c;
    }

    private LinearLayout.LayoutParams margem(int largura) {
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(largura, -2);
        p.setMargins(dp(5), dp(5), dp(5), dp(5));
        return p;
    }

    private LinearLayout linha(LinearLayout pai) {
        LinearLayout l = new LinearLayout(this);
        pai.addView(l, new LinearLayout.LayoutParams(-1, -2));
        return l;
    }

    private TextView cartao(LinearLayout linha, String rotulo) {
        LinearLayout c = caixa();
        texto(c, 11, 0x99FFFFFF, rotulo);
        TextView valor = texto(c, 22, 0xFFFFFFFF, "--");
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, -1, 1);
        p.setMargins(dp(5), dp(5), dp(5), dp(5));
        linha.addView(c, p);
        return valor;
    }

    private void botao(LinearLayout pai, String t, View.OnClickListener acao) {
        TextView b = new TextView(this);
        b.setText(t);
        b.setTextSize(16);
        b.setTextColor(0xFFFFFFFF);
        b.setGravity(Gravity.CENTER);
        b.setPadding(0, dp(15), 0, dp(15));
        GradientDrawable g = new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT,
                new int[]{0xCC00A884, 0xCC5B35D5});
        g.setCornerRadius(dp(28));
        b.setBackground(g);
        b.setClickable(true);
        b.setFocusable(true);
        b.setOnClickListener(acao);
        pai.addView(b, margem(-1));
    }

    @Override
    protected void onResume() {
        super.onResume();
        Nucleo.observar(this);
    }

    @Override
    protected void onPause() {
        super.onPause();
        Nucleo.esquecer(this);
    }

    @Override
    public void atualizou() {
        boolean ok = Nucleo.conectado;
        String ip = Nucleo.prefs.getString("ip", "");
        estado.setText(ok ? "\u25cf Conectado em " + ip
                : Nucleo.procurando || ip.isEmpty() ? "Procurando o ESP32..." : "\u25cb Sem conex\u00e3o com " + ip);
        bateria.definir(Nucleo.porcento, ok);
        Locale l = Locale.getDefault();
        volts.setText(ok ? String.format(l, "%.2f V", Nucleo.volts) : "--");
        celula.setText(ok ? String.format(l, "%.2f V", Nucleo.celula) : "--");
        int min = Math.round(Nucleo.autonomiaHoras() * 60);
        autonomia.setText(ok ? (min / 60) + " h " + (min % 60) + " min" : "--");
        status.setText(ok ? (Status.modo == Status.CARREGANDO && !Status.cheia() ? "\u26a1 " : "")
                + Status.nome() : "Sem leitura");
        status.setTextColor(ok ? Status.cor() : 0xFF999999);
        detalhe.setText(ok ? Status.explicacao() : "Aguardando o ESP32");
        tendencia.setTextSize(16);
        tendencia.setText(!ok ? "--" : Status.modo == Status.CARREGANDO ? "Tomada"
                : Status.modo == Status.DESCARREGANDO ? "Bateria"
                : "Est\u00e1vel");
        int p = Nucleo.porcento;
        saude.setText(!ok ? "--" : p > 75 ? "Cheia" : p > 45 ? "Boa"
                : p > Nucleo.prefs.getInt("limite", 20) ? "M\u00e9dia" : "BAIXA");
        long u = Nucleo.uptime;
        ligado.setText(ok ? (u / 3600) + " h " + (u % 3600 / 60) + " min" : "--");
        baseAutonomia.setText("Autonomia calculada com " + Nucleo.prefs.getInt("mah", 2500)
                + " mAh e " + Nucleo.prefs.getInt("watts", 8) + " W");
        grafico.invalidate();
    }

    @Override
    public void onRequestPermissionsResult(int codigo, String[] p, int[] r) {
        if (codigo == 1 && r.length > 0 && r[0] != PackageManager.PERMISSION_GRANTED) {
            chave.setChecked(false); // o listener salva e para o servico
            aviso("Sem permiss\u00e3o de notifica\u00e7\u00e3o os alertas n\u00e3o funcionam.");
        }
    }

    private void vigiar(boolean sim) {
        Intent i = new Intent(this, MonitorService.class);
        if (!sim) {
            stopService(i);
            return;
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
        if (Build.VERSION.SDK_INT >= 26) startForegroundService(i);
        else startService(i);
    }

    private void procurar() {
        estado.setText("Procurando...");
        Nucleo.procurar(ip -> {
            if (ip == null) {
                aviso("N\u00e3o achei. Digite o IP em Configura\u00e7\u00f5es.");
            } else {
                Nucleo.prefs.edit().putString("ip", ip).apply();
                aviso("Encontrado: " + ip);
            }
        });
    }

    private void aviso(String t) {
        Toast.makeText(this, t, Toast.LENGTH_LONG).show();
    }

    private EditText campo(LinearLayout pai, String rotulo, String valor, int tipo) {
        TextView t = new TextView(this);
        t.setText(rotulo);
        pai.addView(t);
        EditText e = new EditText(this);
        e.setInputType(tipo);
        e.setText(valor);
        pai.addView(e, new LinearLayout.LayoutParams(-1, -2));
        return e;
    }

    private int numero(EditText e, int min, int max, int padrao) {
        try {
            return Math.max(min, Math.min(max, Integer.parseInt(e.getText().toString().trim())));
        } catch (NumberFormatException x) {
            return padrao;
        }
    }

    private void configurar() {
        LinearLayout f = new LinearLayout(this);
        f.setOrientation(LinearLayout.VERTICAL);
        f.setPadding(dp(24), dp(12), dp(24), 0);
        int n = InputType.TYPE_CLASS_NUMBER;
        EditText ip = campo(f, "IP do ESP32", Nucleo.prefs.getString("ip", ""),
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        EditText mah = campo(f, "Capacidade do pack em mAh (c\u00e9lulas em paralelo somam)",
                String.valueOf(Nucleo.prefs.getInt("mah", 2500)), n);
        EditText watts = campo(f, "Consumo do roteador em watts",
                String.valueOf(Nucleo.prefs.getInt("watts", 8)), n);
        EditText limite = campo(f, "Avisar bateria baixa em (%)",
                String.valueOf(Nucleo.prefs.getInt("limite", 20)), n);
        ScrollView s = new ScrollView(this);
        s.addView(f);
        new AlertDialog.Builder(this)
                .setTitle("Configura\u00e7\u00f5es")
                .setView(s)
                .setPositiveButton("Salvar", (x, w) -> {
                    Nucleo.prefs.edit()
                            .putString("ip", ip.getText().toString().trim())
                            .putInt("mah", numero(mah, 100, 100000, 2500))
                            .putInt("watts", numero(watts, 1, 100, 8))
                            .putInt("limite", numero(limite, 5, 80, 20))
                            .apply();
                    atualizou();
                })
                .setNeutralButton("Procurar ESP32", (x, w) -> procurar())
                .setNegativeButton("Cancelar", null)
                .show();
    }
}

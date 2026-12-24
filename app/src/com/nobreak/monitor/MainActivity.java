package com.nobreak.monitor;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;

import java.io.OutputStream;
import java.io.OutputStreamWriter;
import java.io.Writer;
import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.List;
import java.util.Locale;

public class MainActivity extends Activity implements Nucleo.Ouvinte {
    private static final int PEDIDO_AVISOS = 1, PEDIDO_EXPORTAR = 2;
    private static final long[] PERIODOS = {Eixo.HORA, 6 * Eixo.HORA, Eixo.DIA, 7 * Eixo.DIA,
            30 * Eixo.DIA, 0};
    private static final String[] NOMES_PERIODOS = {"1 h", "6 h", "24 h", "7 dias", "30 dias", "Tudo"};

    private final Locale l = Locale.getDefault();
    private Ui ui;
    private final ScrollView[] telas = new ScrollView[4];
    private final TextView[] abas = new TextView[4];
    private int aba;

    // Inicio
    private BateriaView bateria;
    private GraficoView mini;
    private TextView estado, status, detalhe, volts, celula, autonomia, energia, nivel, ligado,
            baseAutonomia, hoje;

    // Graficos
    private GraficoView grafico;
    private DiasView dias;
    private final TextView[] filtros = new TextView[PERIODOS.length];
    private TextView filtroVolts, filtroCarga, filtro7, filtro30, intervalo, minima, media, maxima,
            variacao, tempoBateria, quedas, detalheDia;

    // Eventos
    private LinearLayout listaEventos;
    private TextView resumoEventos;

    // Ajustes
    private Switch chave;
    private EditText campoIp, campoMah, campoWatts, campoLimite;
    private TextView situacaoSync, quantidade;

    private long ultimoResumo;
    private int versaoVista = -1;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        Nucleo.iniciar(this);
        ui = new Ui(this);
        getWindow().setStatusBarColor(0xFF070B1A);
        getWindow().setNavigationBarColor(0xFF070B1A);

        LinearLayout coluna = ui.coluna();
        FrameLayout conteudo = new FrameLayout(this);
        coluna.addView(conteudo, new LinearLayout.LayoutParams(-1, 0, 1));
        for (int i = 0; i < telas.length; i++) {
            telas[i] = new ScrollView(this);
            conteudo.addView(telas[i]);
        }
        montarInicio(pagina(0));
        montarGraficos(pagina(1));
        montarEventos(pagina(2));
        montarAjustes(pagina(3));
        montarAbas(coluna);

        FrameLayout raiz = new FrameLayout(this);
        raiz.addView(new AuroraView(this));
        raiz.addView(coluna);
        if (Build.VERSION.SDK_INT >= 30) {
            raiz.setOnApplyWindowInsetsListener((v, i) -> {
                android.graphics.Insets s = i.getInsets(WindowInsets.Type.systemBars());
                coluna.setPadding(s.left, s.top, s.right, s.bottom);
                return i;
            });
        }
        setContentView(raiz);
        mostrar(b == null ? 0 : b.getInt("aba"));
        if (Nucleo.prefs.getBoolean("vigiar", false)) vigiar(true);
    }

    @Override
    protected void onSaveInstanceState(Bundle b) {
        super.onSaveInstanceState(b);
        b.putInt("aba", aba);
    }

    private LinearLayout pagina(int i) {
        LinearLayout p = ui.coluna();
        p.setPadding(ui.dp(12), ui.dp(16), ui.dp(12), ui.dp(20));
        telas[i].addView(p);
        return p;
    }

    private TextView titulo(LinearLayout pai, String t) {
        TextView v = ui.texto(pai, 26, Ui.BRANCO, t);
        v.setTypeface(Typeface.create("sans-serif-light", Typeface.NORMAL));
        return v;
    }

    // ------------------------------------------------------------ navegacao

    private void montarAbas(LinearLayout coluna) {
        int[] icones = {R.drawable.ic_inicio, R.drawable.ic_grafico, R.drawable.ic_eventos,
                R.drawable.ic_ajustes};
        String[] nomes = {"In\u00edcio", "Gr\u00e1ficos", "Eventos", "Ajustes"};
        LinearLayout barra = new LinearLayout(this);
        barra.setBackgroundColor(0xE60B1026);
        for (int i = 0; i < abas.length; i++) {
            final int qual = i;
            TextView t = new TextView(this);
            t.setText(nomes[i]);
            t.setTextSize(11);
            t.setGravity(Gravity.CENTER);
            t.setPadding(0, ui.dp(8), 0, ui.dp(8));
            Drawable icone = getDrawable(icones[i]).mutate();
            icone.setBounds(0, 0, ui.dp(24), ui.dp(24));
            t.setCompoundDrawables(null, icone, null, null);
            t.setClickable(true);
            t.setFocusable(true);
            t.setOnClickListener(v -> mostrar(qual));
            abas[i] = t;
            barra.addView(t, new LinearLayout.LayoutParams(0, -2, 1));
        }
        coluna.addView(barra, new LinearLayout.LayoutParams(-1, -2));
    }

    private void mostrar(int qual) {
        aba = qual;
        for (int i = 0; i < telas.length; i++) {
            telas[i].setVisibility(i == qual ? View.VISIBLE : View.GONE);
            int cor = i == qual ? Ui.VERDE : Ui.SUAVE;
            abas[i].setTextColor(cor);
            abas[i].getCompoundDrawables()[1].setTint(cor);
        }
        esconderTeclado();
        if (qual == 1) {
            grafico.pedir();
            dias.carregar();
            atualizarGrafico();
        } else if (qual == 2) {
            carregarEventos();
        } else if (qual == 3) {
            preencherAjustes();
        }
        atualizou();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (aba != 0) mostrar(0);
        else super.onBackPressed();
    }

    // ------------------------------------------------------------ inicio

    private void montarInicio(LinearLayout p) {
        titulo(p, "Nobreak");
        estado = ui.texto(p, 13, 0xBBFFFFFF, "Conectando...");
        bateria = new BateriaView(this);
        p.addView(bateria, new LinearLayout.LayoutParams(-1, ui.dp(260)));

        LinearLayout quadro = ui.caixa(p);
        status = ui.texto(quadro, 24, Ui.BRANCO, "--");
        detalhe = ui.texto(quadro, 13, Ui.SUAVE, "");

        LinearLayout a = ui.linha(p);
        volts = ui.cartao(a, "TENS\u00c3O");
        celula = ui.cartao(a, "POR C\u00c9LULA");
        LinearLayout b = ui.linha(p);
        autonomia = ui.cartao(b, "AUTONOMIA (EST.)");
        energia = ui.cartao(b, "ENERGIA (EST.)");
        LinearLayout c = ui.linha(p);
        nivel = ui.cartao(c, "N\u00cdVEL");
        ligado = ui.cartao(c, "ESP32 LIGADO");
        baseAutonomia = ui.texto(p, 11, Ui.SUAVE, "");

        LinearLayout dia = ui.caixa(p);
        ui.rotulo(dia, "HOJE");
        hoje = ui.texto(dia, 14, Ui.BRANCO, "--");

        LinearLayout historico = ui.caixa(p);
        ui.rotulo(historico, "\u00daLTIMA HORA  \u2022  TOQUE PARA AMPLIAR");
        mini = new GraficoView(this, false);
        mini.setOnClickListener(v -> mostrar(1));
        historico.addView(mini, new LinearLayout.LayoutParams(-1, ui.dp(140)));
    }

    private void carregarHoje() {
        Calendar c = Calendar.getInstance();
        c.set(Calendar.HOUR_OF_DAY, 0);
        c.set(Calendar.MINUTE, 0);
        c.set(Calendar.SECOND, 0);
        final long inicio = c.getTimeInMillis() / 1000;
        Nucleo.DADOS.execute(() -> {
            int min = Integer.MAX_VALUE, max = 0;
            for (Banco.Ponto q : Nucleo.banco.agrupado(inicio, Nucleo.agora() + 120, 3600, 0)) {
                min = Math.min(min, q.min);
                max = Math.max(max, q.max);
            }
            List<Evento> ev = Nucleo.banco.eventosDesde(inicio - 2 * Eixo.DIA);
            long bat = Evento.somar(Evento.naBateria(ev, Nucleo.agora(), Nucleo.naBateria()),
                    inicio, Nucleo.agora());
            int n = Evento.quedas(ev, inicio, Nucleo.agora() + 60);
            final String t = max == 0 ? "Ainda sem leituras hoje"
                    : String.format(l, "%.2f V a %.2f V\n", min / 1000f, max / 1000f)
                    + (n == 0 ? "Nenhuma queda de energia registrada"
                    : n + (n == 1 ? " queda" : " quedas") + "  \u2022  " + duracao(bat) + " na bateria");
            Nucleo.UI.post(() -> hoje.setText(t));
        });
    }

    private static String duracao(long segundos) {
        long min = segundos / 60;
        if (min < 1) return segundos + " s";
        return min < 60 ? min + " min" : (min / 60) + " h " + (min % 60) + " min";
    }

    // ------------------------------------------------------------ graficos

    private void montarGraficos(LinearLayout p) {
        titulo(p, "Gr\u00e1ficos");
        LinearLayout periodos = ui.linha(p);
        for (int i = 0; i < PERIODOS.length; i++) {
            final long s = PERIODOS[i];
            filtros[i] = ui.filtro(periodos, NOMES_PERIODOS[i], v -> grafico.definirPeriodo(s));
        }
        LinearLayout tipo = ui.linha(p);
        filtroVolts = ui.filtro(tipo, "Tens\u00e3o (V)", v -> grafico.definirPercentual(false));
        filtroCarga = ui.filtro(tipo, "Carga (%)", v -> grafico.definirPercentual(true));

        LinearLayout quadro = ui.caixa(p);
        intervalo = ui.texto(quadro, 12, Ui.SUAVE, "");
        grafico = new GraficoView(this, true);
        quadro.addView(grafico, new LinearLayout.LayoutParams(-1, ui.dp(300)));
        LinearLayout controles = ui.linha(quadro);
        ui.filtro(controles, "\u25c0", v -> grafico.mover(-0.5f));
        ui.filtro(controles, "Zoom \u2212", v -> grafico.zoom(0.5f));
        ui.filtro(controles, "Zoom +", v -> grafico.zoom(2f));
        ui.filtro(controles, "\u25b6", v -> grafico.mover(0.5f));
        ui.filtro(controles, "Agora", v -> grafico.irParaAgora());
        ui.texto(quadro, 11, Ui.SUAVE, "Pin\u00e7a: zoom \u2022 arraste: navegar \u2022 toque: ver o ponto"
                + " \u2022 toque duplo: 24 h\nFaixa vermelha: na bateria (estimado) \u2022 pontilhado: sem dados");

        LinearLayout a = ui.linha(p);
        minima = ui.cartao(a, "M\u00cdNIMA");
        media = ui.cartao(a, "M\u00c9DIA");
        maxima = ui.cartao(a, "M\u00c1XIMA");
        LinearLayout b = ui.linha(p);
        variacao = ui.cartao(b, "VARIA\u00c7\u00c3O");
        tempoBateria = ui.cartao(b, "NA BATERIA");
        quedas = ui.cartao(b, "QUEDAS");

        LinearLayout porDia = ui.caixa(p);
        ui.rotulo(porDia, "RESUMO POR DIA");
        LinearLayout quantos = ui.linha(porDia);
        filtro7 = ui.filtro(quantos, "Semana", v -> resumoDias(7));
        filtro30 = ui.filtro(quantos, "M\u00eas", v -> resumoDias(30));
        dias = new DiasView(this);
        porDia.addView(dias, new LinearLayout.LayoutParams(-1, ui.dp(160)));
        detalheDia = ui.texto(porDia, 12, Ui.SUAVE, "Toque em um dia para ver os detalhes");
        ui.marcar(filtro7, true);
        dias.aoTocar(dia -> {
            String data = new SimpleDateFormat("EEEE, dd/MM", l).format(new Date(dia.inicio * 1000));
            detalheDia.setText(!dia.temDados ? data + ": sem dados" : data + "\n"
                    + String.format(l, "de %.2f V a %.2f V, m\u00e9dia %.2f V",
                    dia.min / 1000f, dia.max / 1000f, dia.med / 1000f)
                    + "\n" + dia.quedas + (dia.quedas == 1 ? " queda" : " quedas")
                    + ", " + duracao(dia.naBateria) + " na bateria");
            if (dia.temDados) {
                grafico.definirTrecho(dia.inicio, dia.fim);
            }
        });

        ui.botao(p, "Exportar hist\u00f3rico (planilha CSV)", v -> exportar());
        grafico.aoMudar(this::atualizarGrafico);
        grafico.definirPeriodo(Eixo.DIA);
    }

    private void resumoDias(int quantos) {
        ui.marcar(filtro7, quantos == 7);
        ui.marcar(filtro30, quantos == 30);
        detalheDia.setText("Toque em um dia para ver os detalhes");
        dias.definirTotal(quantos);
    }

    private void atualizarGrafico() {
        if (grafico == null || quedas == null) return;
        for (int i = 0; i < PERIODOS.length; i++) {
            ui.marcar(filtros[i], grafico.periodo() == PERIODOS[i]);
        }
        ui.marcar(filtroVolts, !grafico.percentual());
        ui.marcar(filtroCarga, grafico.percentual());
        intervalo.setText(grafico.descricao());
        GraficoView.Resumo r = grafico.resumo();
        boolean tem = r.pontos > 0;
        boolean pct = grafico.percentual();
        minima.setText(!tem ? "--" : pct ? Math.round(r.min) + "%" : String.format(l, "%.2f V", r.min));
        media.setText(!tem ? "--" : pct ? Math.round(r.med) + "%" : String.format(l, "%.2f V", r.med));
        maxima.setText(!tem ? "--" : pct ? Math.round(r.max) + "%" : String.format(l, "%.2f V", r.max));
        variacao.setText(!tem ? "--" : pct ? String.format(l, "%+d%%", Math.round(r.variacao))
                : String.format(l, "%+.2f V", r.variacao));
        tempoBateria.setText(duracao(r.naBateria));
        quedas.setText(String.valueOf(r.quedas));
    }

    private void exportar() {
        Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        i.addCategory(Intent.CATEGORY_OPENABLE);
        i.setType("text/csv");
        i.putExtra(Intent.EXTRA_TITLE, "nobreak-historico.csv");
        try {
            startActivityForResult(i, PEDIDO_EXPORTAR);
        } catch (Exception e) {
            aviso("Este celular n\u00e3o tem onde salvar o arquivo.");
        }
    }

    @Override
    protected void onActivityResult(int pedido, int resultado, Intent dados) {
        super.onActivityResult(pedido, resultado, dados);
        if (pedido != PEDIDO_EXPORTAR || resultado != RESULT_OK || dados == null) return;
        Nucleo.DADOS.execute(() -> {
            String msg = "Hist\u00f3rico salvo";
            try (OutputStream o = getContentResolver().openOutputStream(dados.getData());
                 Writer w = new OutputStreamWriter(o, "UTF-8")) {
                Nucleo.banco.exportar(w);
            } catch (Exception e) {
                msg = "N\u00e3o consegui salvar o arquivo";
            }
            final String t = msg;
            Nucleo.UI.post(() -> aviso(t));
        });
    }

    // ------------------------------------------------------------ eventos

    private void montarEventos(LinearLayout p) {
        titulo(p, "Eventos");
        LinearLayout quadro = ui.caixa(p);
        ui.rotulo(quadro, "\u00daLTIMOS 7 DIAS");
        resumoEventos = ui.texto(quadro, 15, Ui.BRANCO, "--");
        ui.texto(p, 11, Ui.SUAVE, "Os eventos s\u00e3o estimados pela tens\u00e3o e s\u00f3 s\u00e3o registrados"
                + " com o app aberto ou com os alertas ligados.");
        listaEventos = ui.coluna();
        p.addView(listaEventos);
        ui.botao(p, "Limpar eventos", v -> confirmar("Apagar todos os eventos?", () ->
                Nucleo.DADOS.execute(() -> {
                    Nucleo.banco.apagarEventos();
                    Nucleo.UI.post(this::carregarEventos);
                })));
    }

    private void carregarEventos() {
        Nucleo.DADOS.execute(() -> {
            final List<Evento> ev = Nucleo.banco.ultimosEventos(200);
            Nucleo.UI.post(() -> listarEventos(ev));
        });
    }

    private void listarEventos(List<Evento> ev) {
        long agora = Nucleo.agora(), semana = agora - 7 * Eixo.DIA;
        List<long[]> bateria_ = Evento.naBateria(ev, agora, Nucleo.naBateria());
        long maior = 0;
        for (long[] i : bateria_) {
            if (i[1] >= semana) maior = Math.max(maior, i[1] - i[0]);
        }
        int n = Evento.quedas(ev, semana, agora + 60);
        resumoEventos.setText(n == 0 ? "Nenhuma queda de energia registrada"
                : n + (n == 1 ? " queda" : " quedas") + "\nTotal na bateria: "
                + duracao(Evento.somar(bateria_, semana, agora))
                + "\nMaior queda: " + duracao(maior));

        listaEventos.removeAllViews();
        if (ev.isEmpty()) {
            ui.texto(listaEventos, 14, Ui.SUAVE, "\nNada aconteceu ainda.\n");
            return;
        }
        SimpleDateFormat dia = new SimpleDateFormat("EEEE, dd/MM", l);
        SimpleDateFormat hora = new SimpleDateFormat("HH:mm", l);
        String diaAnterior = "";
        for (int i = ev.size() - 1; i >= 0; i--) {
            Evento e = ev.get(i);
            Date quando = new Date(e.t * 1000);
            String d = dia.format(quando);
            if (!d.equals(diaAnterior)) {
                diaAnterior = d;
                ui.rotulo(listaEventos, d.toUpperCase(l));
            }
            LinearLayout c = ui.caixa(listaEventos);
            String nome;
            int cor = Ui.BRANCO;
            if (e.tipo == Evento.QUEDA) {
                nome = "Poss\u00edvel falta de energia";
                cor = 0xFFFFC14D;
            } else if (e.tipo == Evento.VOLTOU) {
                nome = "Energia voltou";
                cor = Ui.VERDE;
                for (long[] iv : bateria_) {
                    if (iv[1] == e.t) nome += " (ficou " + duracao(iv[1] - iv[0]) + " na bateria)";
                }
            } else if (e.tipo == Evento.CHEIA) {
                nome = "Bateria carregada";
                cor = Ui.VERDE;
            } else if (e.tipo == Evento.BAIXA) {
                nome = "Bateria baixa";
                cor = 0xFFFF5C7A;
            } else if (e.tipo == Evento.SEM_SINAL) {
                nome = "Sem contato com o nobreak";
                cor = 0xFFFF5C7A;
            } else {
                nome = "Contato restabelecido";
                cor = 0xFF00B8FF;
            }
            ui.texto(c, 15, cor, "\u25cf  " + nome).setGravity(Gravity.START);
            ui.texto(c, 12, Ui.SUAVE, hora.format(quando)
                    + (e.mv > 0 ? String.format(l, "  \u2022  %.2f V", e.mv / 1000f) : ""))
                    .setGravity(Gravity.START);
        }
    }

    // ------------------------------------------------------------ ajustes

    private Switch opcao(LinearLayout pai, String nome, boolean marcada) {
        Switch s = new Switch(this);
        s.setText(nome);
        s.setTextColor(Ui.BRANCO);
        s.setTextSize(15);
        s.setChecked(marcada);
        s.setPadding(0, ui.dp(6), 0, ui.dp(6));
        pai.addView(s, new LinearLayout.LayoutParams(-1, -2));
        return s;
    }

    private void avisoOpcional(LinearLayout pai, String nome, String chaveAviso) {
        Switch s = opcao(pai, nome, Nucleo.prefs.getBoolean(chaveAviso, true));
        s.setOnCheckedChangeListener((v, sim) ->
                Nucleo.prefs.edit().putBoolean(chaveAviso, sim).apply());
    }

    private EditText campo(LinearLayout pai, String nome, int tipo) {
        ui.texto(pai, 12, Ui.SUAVE, nome).setGravity(Gravity.START);
        EditText e = new EditText(this);
        e.setInputType(tipo);
        e.setTextColor(Ui.BRANCO);
        e.setSingleLine(true);
        pai.addView(e, new LinearLayout.LayoutParams(-1, -2));
        return e;
    }

    private void montarAjustes(LinearLayout p) {
        titulo(p, "Ajustes");

        LinearLayout alertas = ui.caixa(p);
        ui.rotulo(alertas, "NOTIFICA\u00c7\u00d5ES");
        chave = opcao(alertas, "Alertas em segundo plano", Nucleo.prefs.getBoolean("vigiar", false));
        chave.setOnCheckedChangeListener((v, sim) -> {
            Nucleo.prefs.edit().putBoolean("vigiar", sim).apply();
            vigiar(sim);
        });
        avisoOpcional(alertas, "Falta e volta de energia", "av_energia");
        avisoOpcional(alertas, "Bateria carregada", "av_cheia");
        avisoOpcional(alertas, "Bateria baixa", "av_baixa");
        avisoOpcional(alertas, "Perda de sinal", "av_sinal");
        ui.texto(alertas, 11, Ui.SUAVE, "Deixe desligada a economia de bateria do celular para este app.");

        LinearLayout nobreak = ui.caixa(p);
        ui.rotulo(nobreak, "NOBREAK");
        int numero = InputType.TYPE_CLASS_NUMBER;
        campoMah = campo(nobreak, "Capacidade do pack em mAh (c\u00e9lulas em paralelo somam)", numero);
        campoWatts = campo(nobreak, "Consumo do roteador em watts", numero);
        campoLimite = campo(nobreak, "Avisar bateria baixa em (%)", numero);
        campoIp = campo(nobreak, "IP do ESP32 (preenchido sozinho)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        ui.botao(nobreak, "Salvar", v -> salvarAjustes());
        ui.botao(nobreak, "Procurar ESP32 na rede", v -> procurar());

        LinearLayout dados = ui.caixa(p);
        ui.rotulo(dados, "HIST\u00d3RICO");
        quantidade = ui.texto(dados, 14, Ui.BRANCO, "--");
        situacaoSync = ui.texto(dados, 12, Ui.SUAVE, "");
        ui.botao(dados, "Sincronizar com o ESP32", v -> {
            Nucleo.sincronizar(true);
            aviso("Sincronizando...");
        });
        ui.botao(dados, "Apagar hist\u00f3rico do celular", v -> confirmar(
                "Apagar todo o hist\u00f3rico guardado no celular?", () -> Nucleo.DADOS.execute(() -> {
                    Nucleo.banco.apagarHistorico();
                    Nucleo.UI.post(() -> {
                        Nucleo.versao++;
                        preencherAjustes();
                    });
                })));
        ui.texto(p, 11, Ui.SUAVE, "Nobreak 9.1");
    }

    private void preencherAjustes() {
        campoMah.setText(String.valueOf(Nucleo.prefs.getInt("mah", 2500)));
        campoWatts.setText(String.valueOf(Nucleo.prefs.getInt("watts", 8)));
        campoLimite.setText(String.valueOf(Nucleo.prefs.getInt("limite", 20)));
        campoIp.setText(Nucleo.prefs.getString("ip", ""));
        Nucleo.DADOS.execute(() -> {
            final long n = Nucleo.banco.quantidade(), primeiro = Nucleo.banco.primeiro();
            final String t = primeiro < 0 ? "Ainda sem registros"
                    : n + " registros desde "
                    + new SimpleDateFormat("dd/MM HH:mm", l).format(new Date(primeiro * 1000));
            Nucleo.UI.post(() -> quantidade.setText(t));
        });
    }

    private int numero(EditText e, int min, int max, int padrao) {
        try {
            return Math.max(min, Math.min(max, Integer.parseInt(e.getText().toString().trim())));
        } catch (NumberFormatException x) {
            return padrao;
        }
    }

    private void salvarAjustes() {
        Nucleo.prefs.edit()
                .putString("ip", campoIp.getText().toString().trim())
                .putInt("mah", numero(campoMah, 100, 100000, 2500))
                .putInt("watts", numero(campoWatts, 1, 100, 8))
                .putInt("limite", numero(campoLimite, 5, 80, 20))
                .apply();
        esconderTeclado();
        preencherAjustes();
        aviso("Salvo");
    }

    private void esconderTeclado() {
        View foco = getCurrentFocus();
        if (foco != null) {
            ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE))
                    .hideSoftInputFromWindow(foco.getWindowToken(), 0);
            foco.clearFocus();
        }
    }

    private void confirmar(String pergunta, Runnable sim) {
        new AlertDialog.Builder(this)
                .setMessage(pergunta)
                .setPositiveButton("Apagar", (x, w) -> sim.run())
                .setNegativeButton("Cancelar", null)
                .show();
    }

    private void procurar() {
        aviso("Procurando...");
        Nucleo.procurar(ip -> {
            if (ip == null) {
                aviso("N\u00e3o achei. Confira se o celular est\u00e1 no Wi-Fi de casa.");
            } else {
                Nucleo.prefs.edit().putString("ip", ip).apply();
                campoIp.setText(ip);
                aviso("Encontrado: " + ip);
            }
        });
    }

    private void aviso(String t) {
        Toast.makeText(this, t, Toast.LENGTH_SHORT).show();
    }

    private void vigiar(boolean sim) {
        Intent i = new Intent(this, MonitorService.class);
        if (!sim) {
            stopService(i);
            return;
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, PEDIDO_AVISOS);
        }
        if (Build.VERSION.SDK_INT >= 26) startForegroundService(i);
        else startService(i);
    }

    @Override
    public void onRequestPermissionsResult(int codigo, String[] p, int[] r) {
        if (codigo == PEDIDO_AVISOS && r.length > 0 && r[0] != PackageManager.PERMISSION_GRANTED) {
            chave.setChecked(false); // o listener salva e para o servico
            aviso("Sem permiss\u00e3o de notifica\u00e7\u00e3o os alertas n\u00e3o funcionam.");
        }
    }

    // ------------------------------------------------------------ leituras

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
        if (situacaoSync == null) return;
        boolean ok = Nucleo.conectado;
        boolean novidade = versaoVista != Nucleo.versao;
        versaoVista = Nucleo.versao;
        situacaoSync.setText(Nucleo.avisoSync);
        if (aba == 0) {
            atualizarInicio(ok);
            if (novidade || SystemClock.elapsedRealtime() - ultimoResumo >= 10000) {
                ultimoResumo = SystemClock.elapsedRealtime();
                carregarHoje();
            }
            mini.atualizar();
        } else if (aba == 1) {
            grafico.atualizar();
            atualizarGrafico();
            if (novidade) dias.carregar();
        } else if (aba == 2 && novidade) {
            carregarEventos();
        }
    }

    private void atualizarInicio(boolean ok) {
        String ip = Nucleo.prefs.getString("ip", "");
        estado.setText(ok ? "\u25cf Conectado em " + ip
                : Nucleo.procurando || ip.isEmpty() ? "Procurando o ESP32..."
                : "\u25cb Sem conex\u00e3o com " + ip);
        estado.setTextColor(ok ? Ui.VERDE : 0xBBFFFFFF);
        bateria.definir(Nucleo.porcento, ok);
        volts.setText(ok ? String.format(l, "%.2f V", Nucleo.volts) : "--");
        celula.setText(ok ? String.format(l, "%.2f V", Nucleo.celula) : "--");
        int min = Math.round(Nucleo.autonomiaHoras() * 60);
        autonomia.setText(ok ? (min / 60) + " h " + (min % 60) + " min" : "--");
        status.setText(ok ? (Status.modo == Status.CARREGANDO && !Status.cheia() ? "\u26a1 " : "")
                + Status.nome() : "Sem leitura");
        status.setTextColor(ok ? Status.cor() : 0xFF999999);
        detalhe.setText(ok ? Status.explicacao() : "Aguardando o ESP32");
        energia.setText(!ok ? "--" : Status.modo == Status.CARREGANDO ? "Tomada"
                : Status.modo == Status.DESCARREGANDO ? "Bateria" : "Est\u00e1vel");
        int p = Nucleo.porcento;
        nivel.setText(!ok ? "--" : p > 75 ? "Cheia" : p > 45 ? "Boa"
                : p > Nucleo.prefs.getInt("limite", 20) ? "M\u00e9dia" : "BAIXA");
        long u = Nucleo.uptime;
        ligado.setText(ok ? duracao(u) : "--");
        baseAutonomia.setText("Autonomia calculada com " + Nucleo.prefs.getInt("mah", 2500)
                + " mAh e " + Nucleo.prefs.getInt("watts", 8) + " W (mude em Ajustes)");
    }
}

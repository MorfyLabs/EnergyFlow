package com.nobreak.monitor;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.net.Uri;
import android.os.SystemClock;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.view.WindowInsets;
import android.view.inputmethod.InputMethodManager;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.SeekBar;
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
    private static final int PEDIDO_TESTE = 3;
    private static final long[] PERIODOS = {Eixo.HORA, 6 * Eixo.HORA, Eixo.DIA, 7 * Eixo.DIA,
            30 * Eixo.DIA, 0};
    private static final String[] NOMES_PERIODOS = {"1 h", "6 h", "24 h", "7 dias", "30 dias", "Tudo"};

    private final Locale l = Locale.getDefault();
    private Ui ui;
    private final ScrollView[] telas = new ScrollView[4];
    private final TextView[] abas = new TextView[4];
    private int aba;

    // Inicio
    private MedidorView medidor;
    private TextView chipAtualizar, faixaDemo;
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
    private Switch chave, chaveDemo;
    private LinearLayout painelDemo;
    private final TextView[] cenarios = new TextView[Demo.NOMES.length];
    private SeekBar nivelDemo;
    private TextView textoNivelDemo, situacaoAtualizacao, notasAtualizacao, botaoAtualizar;
    private ProgressBar barraAtualizacao;
    private EditText campoUrl;
    private EditText campoIp, campoMah, campoWatts, campoLimite;
    private TextView situacaoSync, quantidade;

    private long ultimoResumo;
    private int versaoVista = -1;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        Nucleo.iniciar(this);
        aplicarTema();
        ui = new Ui(this);

        LinearLayout coluna = ui.coluna();
        faixaDemo = ui.solto(12, Ui.FUNDO, Ui.FORTE, "DEMONSTRAÇÃO  •  toque para sair");
        faixaDemo.setGravity(Gravity.CENTER);
        faixaDemo.setPadding(0, ui.dp(7), 0, ui.dp(7));
        faixaDemo.setBackgroundColor(Ui.AMARELO);
        faixaDemo.setOnClickListener(v -> demonstrar(false));
        coluna.addView(faixaDemo, new LinearLayout.LayoutParams(-1, -2));
        FrameLayout conteudo = new FrameLayout(this);
        coluna.addView(conteudo, new LinearLayout.LayoutParams(-1, 0, 1));
        for (int i = 0; i < telas.length; i++) {
            telas[i] = new ScrollView(this);
            telas[i].setFillViewport(true);
            telas[i].setVerticalScrollBarEnabled(false);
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
        pintarBarras();
        Atualizador.aoMudar = this::mostrarAtualizacao;
        mostrar(b == null ? 0 : b.getInt("aba"));
        if (b != null) { // volta ao mesmo ponto depois de trocar o tema
            final ScrollView tela = telas[aba];
            final int rolagem = b.getInt("rolagem");
            tela.post(() -> tela.scrollTo(0, rolagem));
        }
        // uma vez por dia, ve sozinho se saiu versao nova
        if (b == null && System.currentTimeMillis() - Nucleo.prefs.getLong("atualizacaoVista", 0)
                > Eixo.DIA * 1000) {
            Atualizador.procurar(this);
        }
        if (Nucleo.prefs.getBoolean("vigiar", false)) vigiar(true);
    }

    @Override
    protected void onSaveInstanceState(Bundle b) {
        super.onSaveInstanceState(b);
        b.putInt("aba", aba);
        b.putInt("rolagem", telas[aba].getScrollY());
    }

    private void aplicarTema() {
        int escolha = Nucleo.prefs.getInt("tema", Ui.AUTOMATICO);
        boolean sistemaClaro = (getResources().getConfiguration().uiMode
                & Configuration.UI_MODE_NIGHT_MASK) != Configuration.UI_MODE_NIGHT_YES;
        Ui.tema(escolha == Ui.CLARO || escolha == Ui.AUTOMATICO && sistemaClaro);
        setTheme(Ui.claro ? android.R.style.Theme_DeviceDefault_Light_NoActionBar
                : android.R.style.Theme_DeviceDefault_NoActionBar);
    }

    @SuppressWarnings("deprecation")
    private void pintarBarras() {
        getWindow().setStatusBarColor(Ui.FUNDO);
        getWindow().setNavigationBarColor(Ui.FUNDO);
        if (!Ui.claro) return;
        int marcas = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
        if (Build.VERSION.SDK_INT >= 26) marcas |= View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        getWindow().getDecorView().setSystemUiVisibility(marcas);
    }

    private LinearLayout pagina(int i) {
        LinearLayout p = ui.coluna();
        p.setPadding(ui.dp(12), ui.dp(14), ui.dp(12), ui.dp(12));
        telas[i].addView(p);
        return p;
    }

    private void titulo(LinearLayout pai, String t, String sub) {
        ui.texto(pai, 28, Ui.BRANCO, Ui.FORTE, t).setPadding(ui.dp(6), 0, 0, 0);
        ui.texto(pai, 13, Ui.SUAVE, Ui.NORMAL, sub).setPadding(ui.dp(6), ui.dp(2), 0, ui.dp(10));
    }

    // ------------------------------------------------------------ navegacao

    private void montarAbas(LinearLayout coluna) {
        int[] icones = {R.drawable.ic_inicio, R.drawable.ic_grafico, R.drawable.ic_eventos,
                R.drawable.ic_ajustes};
        String[] nomes = {"Início", "Gráficos", "Eventos", "Ajustes"};
        LinearLayout barra = new LinearLayout(this);
        barra.setPadding(ui.dp(6), ui.dp(6), ui.dp(6), ui.dp(6));
        barra.setBackground(ui.forma(Ui.claro ? 0xFAFFFFFF : 0xF2141A36, 26, Ui.BORDA));
        for (int i = 0; i < abas.length; i++) {
            final int qual = i;
            TextView t = ui.solto(11, Ui.SUAVE, Ui.MEDIO, nomes[i]);
            t.setGravity(Gravity.CENTER);
            t.setPadding(0, ui.dp(7), 0, ui.dp(7));
            Drawable icone = getDrawable(icones[i]).mutate();
            icone.setBounds(0, 0, ui.dp(22), ui.dp(22));
            t.setCompoundDrawables(null, icone, null, null);
            t.setCompoundDrawablePadding(ui.dp(2));
            t.setClickable(true);
            t.setFocusable(true);
            t.setOnClickListener(v -> mostrar(qual));
            abas[i] = t;
            barra.addView(t, new LinearLayout.LayoutParams(0, -2, 1));
        }
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-1, -2);
        p.setMargins(ui.dp(12), ui.dp(2), ui.dp(12), ui.dp(8));
        coluna.addView(barra, p);
    }

    private void mostrar(int qual) {
        if (qual == 0 && aba != 0) medidor.reanimar();
        aba = qual;
        for (int i = 0; i < telas.length; i++) {
            telas[i].setVisibility(i == qual ? View.VISIBLE : View.GONE);
            int cor = i == qual ? Ui.VERDE : Ui.FRACO;
            abas[i].setTextColor(cor);
            abas[i].setBackground(ui.toque(ui.forma(i == qual ? Ui.alfa(Ui.VERDE, 0x22) : 0, 20, 0), 20));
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
        LinearLayout topo = ui.linha(p);
        topo.setGravity(Gravity.CENTER_VERTICAL);
        LinearLayout nome = ui.coluna();
        nome.setPadding(ui.dp(6), 0, 0, 0);
        ui.texto(nome, 26, Ui.BRANCO, Ui.FORTE, "Nobreak");
        estado = ui.texto(nome, 12, Ui.SUAVE, Ui.NORMAL, "Conectando...");
        topo.addView(nome, new LinearLayout.LayoutParams(0, -2, 1));
        chipAtualizar = ui.solto(12, Ui.FUNDO, Ui.FORTE, "Atualizar ↑");
        chipAtualizar.setPadding(ui.dp(12), ui.dp(8), ui.dp(12), ui.dp(8));
        chipAtualizar.setBackground(ui.toque(ui.forma(Ui.VERDE, 16, 0), 16));
        chipAtualizar.setOnClickListener(v -> mostrar(3));
        chipAtualizar.setVisibility(View.GONE);
        topo.addView(chipAtualizar);

        // o medidor ocupa o que sobrar, para a tela caber sem rolar
        boolean baixa = getResources().getConfiguration().screenHeightDp < 760; // celular pequeno
        medidor = new MedidorView(this);
        medidor.modelo(Nucleo.prefs.getInt("modelo", 0));
        if (baixa) medidor.setMinimumHeight(ui.dp(160));
        p.addView(medidor, new LinearLayout.LayoutParams(-1, 0, 1));

        LinearLayout quadro = ui.caixa(p);
        quadro.setGravity(Gravity.CENTER_HORIZONTAL);
        status = ui.texto(quadro, 21, Ui.BRANCO, Ui.FORTE, "--");
        status.setGravity(Gravity.CENTER);
        detalhe = ui.texto(quadro, 12, Ui.SUAVE, Ui.NORMAL, "");
        detalhe.setGravity(Gravity.CENTER);

        LinearLayout a = ui.linha(p);
        volts = ui.cartao(a, "Tensão", Ui.VERDE);
        celula = ui.cartao(a, "Célula", Ui.AZUL);
        autonomia = ui.cartao(a, "Autonomia", Ui.LILAS);
        LinearLayout b = ui.linha(p);
        energia = ui.cartao(b, "Energia", Ui.AMARELO);
        nivel = ui.cartao(b, "Nível", Ui.ROSA);
        ligado = ui.cartao(b, "ESP32 há", Ui.VERMELHO);

        LinearLayout historico = ui.caixa(p);
        historico.setPadding(ui.dp(14), ui.dp(12), ui.dp(14), ui.dp(8));
        ui.rotulo(historico, "Hoje e última hora  ›");
        hoje = ui.texto(historico, 13, Ui.BRANCO, Ui.NORMAL, "--");
        mini = new GraficoView(this, false);
        mini.setOnClickListener(v -> mostrar(1));
        historico.addView(mini, new LinearLayout.LayoutParams(-1, ui.dp(baixa ? 56 : 92)));

        baseAutonomia = ui.texto(p, 11, Ui.FRACO, Ui.NORMAL, "");
        baseAutonomia.setGravity(Gravity.CENTER);
        if (baixa) baseAutonomia.setVisibility(View.GONE);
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
                    : String.format(l, "%.2f a %.2f V  •  ", min / 1000f, max / 1000f)
                    + (n == 0 ? "sem quedas"
                    : n + (n == 1 ? " queda" : " quedas") + "  •  " + duracao(bat) + " na bateria");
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
        titulo(p, "Gráficos", "Como a bateria se comportou");
        LinearLayout periodos = ui.trilho(p);
        for (int i = 0; i < PERIODOS.length; i++) {
            final long s = PERIODOS[i];
            filtros[i] = ui.filtro(periodos, NOMES_PERIODOS[i], v -> grafico.definirPeriodo(s));
        }
        LinearLayout tipo = ui.trilho(p);
        filtroVolts = ui.filtro(tipo, "Tensão (V)", v -> grafico.definirPercentual(false));
        filtroCarga = ui.filtro(tipo, "Carga (%)", v -> grafico.definirPercentual(true));

        LinearLayout quadro = ui.caixa(p);
        quadro.setPadding(ui.dp(10), ui.dp(12), ui.dp(10), ui.dp(10));
        intervalo = ui.texto(quadro, 12, Ui.SUAVE, Ui.NORMAL, "");
        intervalo.setGravity(Gravity.CENTER);
        grafico = new GraficoView(this, true);
        quadro.addView(grafico, new LinearLayout.LayoutParams(-1, ui.dp(250)));
        LinearLayout controles = ui.linha(quadro);
        controles.setPadding(0, ui.dp(8), 0, 0);
        controle(controles, "◀", v -> grafico.mover(-0.5f));
        controle(controles, "−", v -> grafico.zoom(0.5f));
        controle(controles, "+", v -> grafico.zoom(2f));
        controle(controles, "▶", v -> grafico.mover(0.5f));
        controle(controles, "Agora", v -> grafico.irParaAgora());
        TextView dica = ui.texto(quadro, 11, Ui.FRACO, Ui.NORMAL,
                "Pinça: zoom  •  arraste: navegar  •  toque duplo: 24 h\n"
                        + "Vermelho: na bateria  •  pontilhado: sem dados");
        dica.setGravity(Gravity.CENTER);
        dica.setPadding(0, ui.dp(8), 0, 0);

        LinearLayout a = ui.linha(p);
        minima = ui.cartao(a, "Mínima", Ui.AZUL);
        media = ui.cartao(a, "Média", Ui.VERDE);
        maxima = ui.cartao(a, "Máxima", Ui.LILAS);
        LinearLayout b = ui.linha(p);
        variacao = ui.cartao(b, "Variação", Ui.ROSA);
        tempoBateria = ui.cartao(b, "Na bateria", Ui.AMARELO);
        quedas = ui.cartao(b, "Quedas", Ui.VERMELHO);

        LinearLayout porDia = ui.caixa(p);
        ui.rotulo(porDia, "Resumo por dia");
        LinearLayout quantos = ui.trilho(porDia);
        filtro7 = ui.filtro(quantos, "Semana", v -> resumoDias(7));
        filtro30 = ui.filtro(quantos, "Mês", v -> resumoDias(30));
        dias = new DiasView(this);
        porDia.addView(dias, new LinearLayout.LayoutParams(-1, ui.dp(140)));
        detalheDia = ui.texto(porDia, 12, Ui.SUAVE, Ui.NORMAL, "Toque em um dia para ver os detalhes");
        detalheDia.setGravity(Gravity.CENTER);
        ui.marcar(filtro7, true);
        dias.aoTocar(dia -> {
            String data = new SimpleDateFormat("EEEE, dd/MM", l).format(new Date(dia.inicio * 1000));
            detalheDia.setText(!dia.temDados ? data + ": sem dados" : data + "\n"
                    + String.format(l, "de %.2f V a %.2f V, média %.2f V",
                    dia.min / 1000f, dia.max / 1000f, dia.med / 1000f)
                    + "\n" + dia.quedas + (dia.quedas == 1 ? " queda" : " quedas")
                    + ", " + duracao(dia.naBateria) + " na bateria");
            if (dia.temDados) {
                grafico.definirTrecho(dia.inicio, dia.fim);
            }
        });

        ui.botao(p, "Exportar histórico (CSV)", false, v -> exportar());
        grafico.aoMudar(this::atualizarGrafico);
        grafico.definirPeriodo(Eixo.DIA);
    }

    private void controle(LinearLayout linha, String t, View.OnClickListener acao) {
        TextView b = ui.filtro(linha, t, acao);
        b.setTextColor(Ui.BRANCO);
        b.setBackground(ui.toque(ui.forma(Ui.alfa(Ui.TINTA, 0x14), 14, 0), 14));
        LinearLayout.LayoutParams p = (LinearLayout.LayoutParams) b.getLayoutParams();
        p.setMargins(ui.dp(3), 0, ui.dp(3), 0);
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
        titulo(p, "Eventos", "O que aconteceu com o nobreak");
        LinearLayout quadro = ui.caixa(p);
        ui.rotulo(quadro, "Últimos 7 dias");
        resumoEventos = ui.texto(quadro, 16, Ui.BRANCO, Ui.MEDIO, "--");
        TextView nota = ui.texto(p, 11, Ui.FRACO, Ui.NORMAL, "Os eventos são estimados pela tensão e só"
                + " são registrados com o app aberto ou com os alertas ligados.");
        nota.setPadding(ui.dp(6), ui.dp(4), ui.dp(6), ui.dp(4));
        listaEventos = ui.coluna();
        p.addView(listaEventos);
        ui.botao(p, "Limpar eventos", false, v -> confirmar("Apagar todos os eventos?", () -> {
            final Banco alvo = Nucleo.banco;
            Nucleo.DADOS.execute(() -> {
                alvo.apagarEventos();
                Nucleo.UI.post(this::carregarEventos);
            });
        }));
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
            TextView nada = ui.texto(listaEventos, 14, Ui.SUAVE, Ui.NORMAL,
                    "◡‿◡\nTudo calmo por aqui.");
            nada.setGravity(Gravity.CENTER);
            nada.setPadding(0, ui.dp(28), 0, ui.dp(28));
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
                String bonito = d.substring(0, 1).toUpperCase(l) + d.substring(1);
                ui.rotulo(listaEventos, bonito).setPadding(ui.dp(8), ui.dp(12), 0, ui.dp(2));
            }
            String nome, sinal;
            int cor;
            if (e.tipo == Evento.QUEDA) {
                nome = "Possível falta de energia";
                sinal = "!";
                cor = Ui.AMARELO;
            } else if (e.tipo == Evento.VOLTOU) {
                nome = "Energia voltou";
                sinal = "↑";
                cor = Ui.VERDE;
                for (long[] iv : bateria_) {
                    if (iv[1] == e.t) nome += " (ficou " + duracao(iv[1] - iv[0]) + " na bateria)";
                }
            } else if (e.tipo == Evento.CHEIA) {
                nome = "Bateria carregada";
                sinal = "✓";
                cor = Ui.VERDE;
            } else if (e.tipo == Evento.BAIXA) {
                nome = "Bateria baixa";
                sinal = "↓";
                cor = Ui.VERMELHO;
            } else if (e.tipo == Evento.SEM_SINAL) {
                nome = "Sem contato com o nobreak";
                sinal = "×";
                cor = Ui.VERMELHO;
            } else {
                nome = "Contato restabelecido";
                sinal = "≈";
                cor = Ui.AZUL;
            }
            LinearLayout c = ui.caixa(listaEventos);
            c.setOrientation(LinearLayout.HORIZONTAL);
            c.setGravity(Gravity.CENTER_VERTICAL);
            c.setPadding(ui.dp(12), ui.dp(12), ui.dp(12), ui.dp(12));
            TextView bola = ui.solto(17, cor, Ui.FORTE, sinal);
            bola.setGravity(Gravity.CENTER);
            bola.setBackground(ui.forma(Ui.alfa(cor, 0x26), 18, 0));
            c.addView(bola, new LinearLayout.LayoutParams(ui.dp(36), ui.dp(36)));
            LinearLayout textos = ui.coluna();
            textos.setPadding(ui.dp(12), 0, 0, 0);
            ui.texto(textos, 14, Ui.BRANCO, Ui.MEDIO, nome);
            ui.texto(textos, 12, Ui.SUAVE, Ui.NORMAL, hora.format(quando)
                    + (e.mv > 0 ? String.format(l, "  •  %.2f V", e.mv / 1000f) : ""));
            c.addView(textos, new LinearLayout.LayoutParams(0, -2, 1));
        }
    }

    // ------------------------------------------------------------ ajustes

    private void avisoOpcional(LinearLayout pai, String nome, String chaveAviso) {
        Switch s = ui.chave(pai, nome, Nucleo.prefs.getBoolean(chaveAviso, true));
        s.setOnCheckedChangeListener((v, sim) ->
                Nucleo.prefs.edit().putBoolean(chaveAviso, sim).apply());
    }

    private EditText campo(LinearLayout pai, String nome, int tipo) {
        ui.texto(pai, 12, Ui.SUAVE, Ui.NORMAL, nome).setPadding(ui.dp(2), ui.dp(8), 0, ui.dp(4));
        EditText e = new EditText(this);
        e.setInputType(tipo);
        e.setTextColor(Ui.BRANCO);
        e.setHintTextColor(Ui.FRACO);
        e.setTextSize(15);
        e.setTypeface(Ui.fonte(this, Ui.MEDIO));
        e.setSingleLine(true);
        e.setBackground(ui.forma(Ui.alfa(Ui.TINTA, 0x12), 14, Ui.BORDA));
        e.setPadding(ui.dp(14), ui.dp(11), ui.dp(14), ui.dp(11));
        pai.addView(e, new LinearLayout.LayoutParams(-1, -2));
        return e;
    }

    private void montarAjustes(LinearLayout p) {
        titulo(p, "Ajustes", "Deixe do seu jeitinho");

        LinearLayout demo = ui.caixa(p);
        ui.rotulo(demo, "Demonstração");
        chaveDemo = ui.chave(demo, "Emular dados", Nucleo.demo);
        ui.texto(demo, 12, Ui.FRACO, Ui.NORMAL, "Mostra o app com valores de mentira. Seu histórico"
                + " não muda, e os alertas reais ficam pausados enquanto estiver ligado.");
        painelDemo = ui.coluna();
        painelDemo.setPadding(0, ui.dp(10), 0, 0);
        demo.addView(painelDemo);
        LinearLayout grade = null;
        for (int i = 0; i < Demo.NOMES.length; i++) {
            final int qual = i;
            if (i == 0 || i == 1 || i == 4) grade = ui.linha(painelDemo);
            cenarios[i] = ui.filtro(grade, Demo.NOMES[i], v -> {
                Demo.escolher(qual);
                Nucleo.aplicarDemo();
                preencherDemo();
                atualizou();
            });
            ((LinearLayout.LayoutParams) cenarios[i].getLayoutParams())
                    .setMargins(ui.dp(3), ui.dp(3), ui.dp(3), ui.dp(3));
        }
        textoNivelDemo = ui.texto(painelDemo, 13, Ui.BRANCO, Ui.MEDIO, "");
        textoNivelDemo.setPadding(0, ui.dp(12), 0, ui.dp(6));
        nivelDemo = new SeekBar(this);
        nivelDemo.setMax(100);
        nivelDemo.setProgressTintList(ColorStateList.valueOf(Ui.VERDE));
        nivelDemo.setThumbTintList(ColorStateList.valueOf(Ui.VERDE));
        nivelDemo.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar s, int valor, boolean doUsuario) {
                if (!doUsuario) return;
                // mexer no nivel durante o automatico para a volta no estado "estavel"
                if (Demo.cenario == Demo.AUTOMATICO) Demo.escolher(Demo.ESTAVEL);
                Demo.porcento = valor;
                Nucleo.aplicarDemo();
                preencherDemo();
                atualizou();
            }

            @Override
            public void onStartTrackingTouch(SeekBar s) {
            }

            @Override
            public void onStopTrackingTouch(SeekBar s) {
            }
        });
        painelDemo.addView(nivelDemo, new LinearLayout.LayoutParams(-1, ui.dp(34)));
        ui.botao(painelDemo, "Ver na tela inicial", true, v -> mostrar(0));
        chaveDemo.setOnCheckedChangeListener((v, sim) -> demonstrar(sim));

        montarAparencia(p);

        LinearLayout app = ui.caixa(p);
        ui.rotulo(app, "Atualização do app");
        ui.texto(app, 16, Ui.BRANCO, Ui.MEDIO, "Versão " + Atualizador.versaoAtual(this));
        situacaoAtualizacao = ui.texto(app, 12, Ui.SUAVE, Ui.NORMAL, "");
        notasAtualizacao = ui.texto(app, 13, Ui.BRANCO, Ui.NORMAL, "");
        barraAtualizacao = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
        barraAtualizacao.setProgressTintList(ColorStateList.valueOf(Ui.VERDE));
        app.addView(barraAtualizacao, new LinearLayout.LayoutParams(-1, -2));
        botaoAtualizar = ui.botao(app, "Procurar atualização", true, v -> {
            if (Atualizador.estado == Atualizador.DISPONIVEL) Atualizador.instalar(this);
            else Atualizador.procurar(this);
        });

        LinearLayout alertas = ui.caixa(p);
        ui.rotulo(alertas, "Notificações");
        chave = ui.chave(alertas, "Alertas em segundo plano", Nucleo.prefs.getBoolean("vigiar", false));
        chave.setOnCheckedChangeListener((v, sim) -> {
            Nucleo.prefs.edit().putBoolean("vigiar", sim).apply();
            vigiar(sim);
        });
        avisoOpcional(alertas, "Falta e volta de energia", "av_energia");
        avisoOpcional(alertas, "Bateria carregada", "av_cheia");
        avisoOpcional(alertas, "Bateria baixa", "av_baixa");
        avisoOpcional(alertas, "Perda de sinal", "av_sinal");
        ui.botao(alertas, "Testar notificação", false, v -> testarAviso());
        ui.texto(alertas, 12, Ui.FRACO, Ui.NORMAL,
                "Os alertas só chegam com \"Alertas em segundo plano\" ligado. Deixe desligada"
                        + " a economia de bateria do celular para este app.");

        LinearLayout nobreak = ui.caixa(p);
        ui.rotulo(nobreak, "Nobreak");
        int numero = InputType.TYPE_CLASS_NUMBER;
        campoMah = campo(nobreak, "Capacidade do pack em mAh (paralelo soma)", numero);
        campoWatts = campo(nobreak, "Consumo do roteador em watts", numero);
        campoLimite = campo(nobreak, "Avisar bateria baixa em (%)", numero);
        campoIp = campo(nobreak, "IP do ESP32 (preenchido sozinho)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        campoUrl = campo(nobreak, "Endereço de atualização (vazio = padrão)",
                InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        ui.botao(nobreak, "Salvar", true, v -> salvarAjustes());
        ui.botao(nobreak, "Procurar ESP32 na rede", false, v -> procurar());

        LinearLayout dados = ui.caixa(p);
        ui.rotulo(dados, "Histórico");
        quantidade = ui.texto(dados, 14, Ui.BRANCO, Ui.MEDIO, "--");
        situacaoSync = ui.texto(dados, 12, Ui.SUAVE, Ui.NORMAL, "");
        ui.botao(dados, "Sincronizar com o ESP32", false, v -> {
            if (Nucleo.demo) {
                aviso("Desligue a demonstração primeiro.");
                return;
            }
            Nucleo.sincronizar(true);
            aviso("Sincronizando...");
        });
        ui.botao(dados, "Apagar histórico do celular", false, v -> confirmar(
                "Apagar todo o histórico guardado no celular?", () -> {
                    final Banco alvo = Nucleo.banco;
                    Nucleo.DADOS.execute(() -> {
                        alvo.apagarHistorico();
                        Nucleo.UI.post(() -> {
                            Nucleo.versao++;
                            preencherAjustes();
                        });
                    });
                }));
        mostrarAtualizacao();
    }

    private void montarAparencia(LinearLayout p) {
        LinearLayout visual = ui.caixa(p);
        ui.rotulo(visual, "Aparência");
        LinearLayout temas = ui.trilho(visual);
        String[] nomes = {"Claro", "Escuro", "Automático"};
        int atual = Nucleo.prefs.getInt("tema", Ui.AUTOMATICO);
        for (int i = 0; i < nomes.length; i++) {
            final int qual = i;
            TextView t = ui.filtro(temas, nomes[i], v -> {
                if (Nucleo.prefs.getInt("tema", Ui.AUTOMATICO) == qual) return;
                Nucleo.prefs.edit().putInt("tema", qual).apply();
                recreate();
            });
            ui.marcar(t, atual == i);
        }
        ui.texto(visual, 14, Ui.BRANCO, Ui.MEDIO, "Modelo do mascote")
                .setPadding(ui.dp(4), ui.dp(12), 0, ui.dp(4));
        final LinearLayout[] itens = new LinearLayout[MedidorView.MODELOS.length];
        LinearLayout fila = null;
        for (int i = 0; i < itens.length; i++) {
            final int qual = i;
            if (i % 3 == 0) fila = ui.linha(visual);
            LinearLayout item = ui.coluna();
            item.setPadding(ui.dp(4), ui.dp(6), ui.dp(4), ui.dp(8));
            MedidorView mini = new MedidorView(this);
            mini.modelo(i);
            mini.parado();
            mini.setMinimumHeight(0);
            mini.definir(72, true, MedidorView.FELIZ, 20, 0);
            item.addView(mini, new LinearLayout.LayoutParams(-1, ui.dp(96)));
            ui.texto(item, 12, Ui.BRANCO, Ui.MEDIO, MedidorView.MODELOS[i]).setGravity(Gravity.CENTER);
            item.setContentDescription("Modelo " + MedidorView.MODELOS[i]);
            item.setClickable(true);
            item.setFocusable(true);
            item.setOnClickListener(v -> {
                Nucleo.prefs.edit().putInt("modelo", qual).apply();
                medidor.modelo(qual);
                marcarModelo(itens, qual);
            });
            itens[i] = item;
            LinearLayout.LayoutParams q = new LinearLayout.LayoutParams(0, -2, 1);
            q.setMargins(ui.dp(3), ui.dp(3), ui.dp(3), ui.dp(3));
            fila.addView(item, q);
        }
        for (int i = itens.length; i % 3 != 0; i++) { // completa a ultima linha
            LinearLayout.LayoutParams q = new LinearLayout.LayoutParams(0, 1, 1);
            q.setMargins(ui.dp(3), 0, ui.dp(3), 0);
            fila.addView(new View(this), q);
        }
        marcarModelo(itens, Nucleo.prefs.getInt("modelo", 0));
    }

    private void marcarModelo(LinearLayout[] itens, int escolhido) {
        for (int i = 0; i < itens.length; i++) {
            boolean sim = i == escolhido;
            itens[i].setBackground(ui.toque(ui.forma(sim ? Ui.alfa(Ui.VERDE, 0x26)
                    : Ui.alfa(Ui.TINTA, 0x0C), 18, sim ? Ui.VERDE : 0), 18));
        }
    }

    private void demonstrar(boolean sim) {
        if (Nucleo.demo == sim) return;
        Nucleo.demonstrar(sim);
        chaveDemo.setChecked(sim);
        grafico.definirPeriodo(Eixo.DIA);
        mini.definirPeriodo(Eixo.HORA);
        dias.carregar();
        ultimoResumo = 0;
        preencherDemo();
        if (aba == 2) carregarEventos();
        if (aba == 3) preencherAjustes();
        atualizou();
    }

    private void preencherDemo() {
        faixaDemo.setVisibility(Nucleo.demo ? View.VISIBLE : View.GONE);
        painelDemo.setVisibility(Nucleo.demo ? View.VISIBLE : View.GONE);
        for (int i = 0; i < cenarios.length; i++) {
            boolean sim = Demo.cenario == i;
            ui.marcar(cenarios[i], sim);
            if (!sim) cenarios[i].setBackground(ui.toque(ui.forma(Ui.alfa(Ui.TINTA, 0x12), 15, 0), 15));
        }
        nivelDemo.setEnabled(Demo.cenario != Demo.SEM_CONEXAO);
        nivelDemo.setProgress(Demo.porcento);
        textoNivelDemo.setText("Nível emulado: " + Demo.porcento + "%");
    }

    private void mostrarAtualizacao() {
        if (botaoAtualizar == null) return;
        int e = Atualizador.estado;
        situacaoAtualizacao.setText(Atualizador.mensagem);
        situacaoAtualizacao.setTextColor(e == Atualizador.ERRO ? Ui.VERMELHO
                : e == Atualizador.DISPONIVEL || e == Atualizador.EM_DIA ? Ui.VERDE : Ui.SUAVE);
        situacaoAtualizacao.setVisibility(Atualizador.mensagem.isEmpty() ? View.GONE : View.VISIBLE);
        notasAtualizacao.setText(Atualizador.notas);
        notasAtualizacao.setVisibility(e == Atualizador.DISPONIVEL && !Atualizador.notas.isEmpty()
                ? View.VISIBLE : View.GONE);
        barraAtualizacao.setProgress(Atualizador.progresso);
        barraAtualizacao.setVisibility(e == Atualizador.BAIXANDO ? View.VISIBLE : View.GONE);
        botaoAtualizar.setText(e == Atualizador.DISPONIVEL ? "Baixar e instalar " + Atualizador.nova
                : "Procurar atualização");
        botaoAtualizar.setEnabled(e != Atualizador.PROCURANDO && e != Atualizador.BAIXANDO);
        botaoAtualizar.setAlpha(botaoAtualizar.isEnabled() ? 1 : 0.5f);
        chipAtualizar.setVisibility(e == Atualizador.DISPONIVEL ? View.VISIBLE : View.GONE);
    }

    private void preencherAjustes() {
        campoMah.setText(String.valueOf(Nucleo.prefs.getInt("mah", 2500)));
        campoWatts.setText(String.valueOf(Nucleo.prefs.getInt("watts", 8)));
        campoLimite.setText(String.valueOf(Nucleo.prefs.getInt("limite", 20)));
        campoIp.setText(Nucleo.prefs.getString("ip", ""));
        campoUrl.setText(Nucleo.prefs.getString("url_atualizacao", ""));
        campoUrl.setHint("releases do GitHub");
        preencherDemo();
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
                .putString("url_atualizacao", campoUrl.getText().toString().trim())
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
        new AlertDialog.Builder(this, Ui.claro ? android.R.style.Theme_DeviceDefault_Light_Dialog_Alert
                : android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setMessage(pergunta)
                .setPositiveButton("Apagar", (x, w) -> sim.run())
                .setNegativeButton("Cancelar", null)
                .show();
    }

    private void procurar() {
        if (Nucleo.demo) {
            aviso("Desligue a demonstração primeiro.");
            return;
        }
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

    /** Manda um alerta de exemplo para conferir se o celular deixa aparecer. */
    private void testarAviso() {
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
                && !Nucleo.prefs.getBoolean("pediuTeste", false)) {
            Nucleo.prefs.edit().putBoolean("pediuTeste", true).apply();
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, PEDIDO_TESTE);
            return;
        }
        if (MonitorService.testar(this)) {
            aviso("Enviada. Veja a barra de notificações.");
        } else {
            aviso("O Android está bloqueando. Ligue as notificações deste app.");
            Intent i = Build.VERSION.SDK_INT >= 26
                    ? new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                    .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName())
                    : new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                    Uri.parse("package:" + getPackageName()));
            startActivity(i);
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
            requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, PEDIDO_AVISOS);
        }
        if (Build.VERSION.SDK_INT >= 26) startForegroundService(i);
        else startService(i);
    }

    @Override
    public void onRequestPermissionsResult(int codigo, String[] p, int[] r) {
        if (codigo == PEDIDO_TESTE && r.length > 0) testarAviso();
        if (codigo == PEDIDO_AVISOS && r.length > 0 && r[0] == PackageManager.PERMISSION_GRANTED
                && Nucleo.prefs.getBoolean("vigiar", false)) {
            vigiar(true); // mostra o aviso fixo que antes estava bloqueado
        }
        if (codigo == PEDIDO_AVISOS && r.length > 0 && r[0] != PackageManager.PERMISSION_GRANTED) {
            chave.setChecked(false); // o listener salva e para o servico
            aviso("Sem permiss\u00e3o de notifica\u00e7\u00e3o os alertas n\u00e3o funcionam.");
        }
    }

    // ------------------------------------------------------------ leituras

    @Override
    protected void onDestroy() {
        Atualizador.aoMudar = null;
        super.onDestroy();
    }

    @Override
    protected void onResume() {
        super.onResume();
        preencherDemo();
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
        estado.setText(Nucleo.demo ? (ok ? "● Dados emulados" : "○ Emulando falta de sinal")
                : ok ? "● Conectado em " + ip
                : Nucleo.procurando || ip.isEmpty() ? "Procurando o ESP32..."
                : "○ Sem conexão com " + ip);
        estado.setTextColor(ok ? Ui.VERDE : Ui.SUAVE);
        int p = Nucleo.porcento, limite = Nucleo.prefs.getInt("limite", 20);
        boolean carregando = Status.modo == Status.CARREGANDO && !Status.cheia();
        int humor = carregando ? MedidorView.CARREGANDO
                : p <= limite && !Status.cheia() ? MedidorView.PREOCUPADO
                : Status.modo == Status.DESCARREGANDO ? MedidorView.ATENTO : MedidorView.FELIZ;
        int fluxo = Status.cheia() ? 0 : Status.modo == Status.CARREGANDO ? 1
                : Status.modo == Status.DESCARREGANDO ? -1 : 0;
        medidor.definir(p, ok, humor, limite, fluxo);
        volts.setText(ok ? String.format(l, "%.2f V", Nucleo.volts) : "--");
        celula.setText(ok ? String.format(l, "%.2f V", Nucleo.celula) : "--");
        int min = Math.round(Nucleo.autonomiaHoras() * 60);
        autonomia.setText(ok ? (min / 60) + "h " + (min % 60) + "m" : "--");
        status.setText(ok ? (carregando ? "⚡ " : "") + Status.nome() : "Sem leitura");
        status.setTextColor(ok ? Status.cor() : Ui.SUAVE);
        detalhe.setText(ok ? Status.explicacao() : "Aguardando o ESP32");
        energia.setText(!ok ? "--" : Status.modo == Status.CARREGANDO ? "Tomada"
                : Status.modo == Status.DESCARREGANDO ? "Bateria" : "Estável");
        nivel.setText(!ok ? "--" : p > 75 ? "Cheia" : p > 45 ? "Boa" : p > limite ? "Média" : "Baixa");
        long u = Nucleo.uptime;
        ligado.setText(!ok ? "--" : u >= 86400 ? (u / 86400) + "d " + (u % 86400 / 3600) + "h"
                : u >= 3600 ? (u / 3600) + "h " + (u % 3600 / 60) + "m" : (u / 60) + " min");
        baseAutonomia.setText("Autonomia estimada com " + Nucleo.prefs.getInt("mah", 2500)
                + " mAh e " + Nucleo.prefs.getInt("watts", 8) + " W");
    }
}

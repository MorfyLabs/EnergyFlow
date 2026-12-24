package com.nobreak.monitor;

import android.content.Context;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.LinkAddress;
import android.net.LinkProperties;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.Inet4Address;
import java.net.InetAddress;
import java.net.URL;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Leitura do ESP32, historico e eventos, compartilhados pela tela e pelo servico. */
final class Nucleo {
    interface Ouvinte {
        void atualizou();

        default void evento(int tipo) {
        }
    }

    interface Retorno { void fim(String resultado); }

    static final Handler UI = new Handler(Looper.getMainLooper());
    private static final ExecutorService REDE = Executors.newSingleThreadExecutor();
    private static final ExecutorService SYNC = Executors.newSingleThreadExecutor();
    static final ExecutorService DADOS = Executors.newSingleThreadExecutor(); // banco
    private static final List<Ouvinte> OUVINTES = new ArrayList<>();

    static SharedPreferences prefs;
    static volatile Banco banco; // o real, ou o de demonstracao
    private static Banco bancoReal, bancoDemo;
    private static Context contexto;
    static boolean demo;
    static boolean conectado, procurando;
    static float volts, celula;
    static int porcento;
    static long uptime, ultimaResposta;
    static int versao; // muda quando entra evento ou historico novo
    static String avisoSync = "Aguardando conex\u00e3o com o ESP32";

    private static boolean rodando, sincronizando;
    private static ConnectivityManager cm;
    private static volatile Network wifi;
    private static int falhas;
    private static long ultimaBusca = -100000, ultimaSync = -1000000;

    // minuto que esta sendo acumulado para o historico
    private static long minuto = -1, gravado = -100000, soma;
    private static int quantos, menor, maior;

    // estado usado para detectar eventos
    private static int ultimoModo = Status.INDEFINIDO;
    private static Boolean eraCheia;
    private static boolean emQueda, avisouBaixa, semSinal;
    private static long baixaDesde, ultimaBoa;

    static synchronized void iniciar(Context c) {
        if (prefs != null) return;
        Context app = c.getApplicationContext();
        prefs = app.getSharedPreferences("nobreak", Context.MODE_PRIVATE);
        contexto = app;
        banco = bancoReal = new Banco(app, "historico.db");
        DADOS.execute(bancoReal::limparAntigos);
        ultimaResposta = SystemClock.elapsedRealtime();
        // Uma queda em andamento so continua valendo se o app a viu ha pouco
        emQueda = prefs.getLong("quedaDesde", 0) > 0 && agora() - prefs.getLong("vistoEm", 0) < 180;

        // Sem internet o Android pode preferir os dados moveis: prende o app ao Wi-Fi
        cm = (ConnectivityManager) app.getSystemService(Context.CONNECTIVITY_SERVICE);
        cm.registerNetworkCallback(new NetworkRequest.Builder()
                .addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build(),
                new ConnectivityManager.NetworkCallback() {
                    @Override public void onAvailable(Network n) {
                        wifi = n;
                        cm.bindProcessToNetwork(n);
                    }
                    @Override public void onLost(Network n) {
                        wifi = null;
                        cm.bindProcessToNetwork(null);
                    }
                });
    }

    /** Hora atual em segundos. */
    static long agora() {
        return System.currentTimeMillis() / 1000;
    }

    static boolean naBateria() {
        return demo ? Demo.naBateria() : emQueda;
    }

    /** Liga ou desliga os dados emulados. O historico real nao e tocado. */
    static void demonstrar(boolean sim) {
        if (sim == demo) return;
        if (sim) {
            salvarMinuto();
            quantos = 0;
            minuto = -1;
            demo = true;
            procurando = false;
            if (bancoDemo == null) bancoDemo = new Banco(contexto, "demo.db");
            banco = bancoDemo;
            final Banco alvo = bancoDemo;
            final long t = agora();
            DADOS.execute(() -> Demo.preencher(alvo, t));
            Demo.reiniciar();
            aplicarDemo();
        } else {
            demo = false;
            banco = bancoReal;
            Status.reiniciar();
            ultimoModo = Status.INDEFINIDO;
            eraCheia = null;
            baixaDesde = 0;
            conectado = false;
            falhas = 0;
            porcento = 0;
            ultimaResposta = SystemClock.elapsedRealtime();
        }
        versao++;
        avisarTodos();
        UI.removeCallbacks(consultar);
        if (rodando) UI.post(consultar);
    }

    /** Gera a proxima leitura emulada. */
    static void aplicarDemo() {
        Demo.Leitura r = Demo.ler(SystemClock.elapsedRealtime());
        conectado = r.conectado;
        porcento = r.porcento;
        volts = r.volts;
        celula = r.volts / 3f;
        uptime = r.uptime;
        Status.demonstrar(r.modo, r.cheia);
        avisoSync = "Demonstra\u00e7\u00e3o: nada \u00e9 lido do ESP32";
    }

    static void observar(Ouvinte o) {
        if (!OUVINTES.contains(o)) OUVINTES.add(o);
        if (!rodando) {
            rodando = true;
            conectado = false;
            ultimaResposta = SystemClock.elapsedRealtime();
            consultar.run();
        }
        o.atualizou();
    }

    static void esquecer(Ouvinte o) {
        OUVINTES.remove(o);
        if (OUVINTES.isEmpty()) {
            rodando = false;
            UI.removeCallbacks(consultar);
            salvarMinuto();
        }
    }

    private static void avisarTodos() {
        for (Ouvinte o : new ArrayList<>(OUVINTES)) o.atualizou();
    }

    private static final Runnable consultar = new Runnable() {
        @Override public void run() {
            UI.removeCallbacks(this);
            if (demo) {
                aplicarDemo();
                avisarTodos();
                if (rodando) UI.postDelayed(this, 1000);
                return;
            }
            final String ip = prefs.getString("ip", "");
            // Sem IP ou sem resposta: procura sozinho (menos vezes quando e so o servico)
            boolean telaAberta = false;
            for (Ouvinte o : OUVINTES) telaAberta |= o instanceof MainActivity;
            long relogio = SystemClock.elapsedRealtime();
            final boolean buscar = wifi != null && (ip.isEmpty() || falhas >= 2)
                    && relogio - ultimaBusca >= (telaAberta ? 10000 : 60000);
            if (buscar) {
                ultimaBusca = relogio;
                procurando = true;
                avisarTodos();
            }
            REDE.execute(() -> {
                String alvo = ip;
                if (buscar) {
                    String achado = buscarEsp();
                    if (achado != null) {
                        alvo = achado;
                        prefs.edit().putString("ip", achado).apply();
                    }
                }
                JSONObject lido = null;
                if (!alvo.isEmpty()) {
                    try {
                        lido = new JSONObject(http("http://" + alvo + "/api", 2500));
                    } catch (Exception e) {
                        // sem resposta: vira "desconectado"
                    }
                }
                final JSONObject j = lido;
                UI.post(() -> {
                    procurando = false;
                    aplicar(j);
                });
            });
        }
    };

    private static void aplicar(JSONObject j) {
        if (demo) return; // resposta que chegou depois de ligar a demonstracao
        conectado = j != null && j.has("tensao");
        falhas = conectado ? 0 : falhas + 1;
        long relogio = SystemClock.elapsedRealtime();
        if (conectado) {
            volts = (float) j.optDouble("tensao");
            uptime = j.optLong("uptime");
            ultimaResposta = relogio;
            Status.atualizar();
            celula = volts / 3f;
            porcento = Detector.porcentagem(volts);
            acumular(Math.round(volts * 1000));
            detectar(relogio);
            sincronizar(false);
        } else if (!semSinal && !prefs.getString("ip", "").isEmpty()
                && relogio - ultimaResposta > 90000) {
            semSinal = true;
            registrar(Evento.SEM_SINAL);
        }
        avisarTodos();
        UI.removeCallbacks(consultar);
        if (rodando) UI.postDelayed(consultar, 2000);
    }

    private static void acumular(int mv) {
        long t = agora();
        t -= t % 60;
        if (t != minuto) {
            salvarMinuto();
            minuto = t;
            soma = 0;
            quantos = 0;
            menor = mv;
            maior = mv;
        }
        soma += mv;
        quantos++;
        menor = Math.min(menor, mv);
        maior = Math.max(maior, mv);
        if (SystemClock.elapsedRealtime() - gravado >= 10000) salvarMinuto();
    }

    private static void salvarMinuto() {
        if (quantos == 0) return;
        final long t = minuto;
        final int med = (int) (soma / quantos), min = menor, max = maior;
        gravado = SystemClock.elapsedRealtime();
        final Banco alvo = bancoReal;
        DADOS.execute(() -> alvo.gravar(t, med, min, max));
        prefs.edit().putLong("vistoEm", agora()).apply();
    }

    private static void detectar(long relogio) {
        long parado = ultimaBoa > 0 ? relogio - ultimaBoa : 0;
        boolean lacuna = parado > 60000; // o Detector acabou de recomecar
        // Ficou muito tempo sem ler: o que aconteceu no meio e desconhecido
        if (parado > 180000) {
            encerrarQueda();
            ultimoModo = Status.INDEFINIDO;
            eraCheia = null;
            baixaDesde = 0;
        }
        ultimaBoa = relogio;
        if (semSinal) {
            semSinal = false;
            registrar(Evento.SINAL);
        }
        int modo = Status.modo;
        int mudanca = Evento.transicao(emQueda, ultimoModo, modo, Status.cheia(), lacuna);
        if (mudanca == Evento.QUEDA) {
            emQueda = true;
            prefs.edit().putLong("quedaDesde", agora()).apply();
            registrar(Evento.QUEDA);
        } else if (mudanca == Evento.VOLTOU) {
            encerrarQueda();
            registrar(Evento.VOLTOU);
        }
        ultimoModo = modo;

        boolean cheia = Status.cheia();
        if (cheia && Boolean.FALSE.equals(eraCheia) && modo == Status.CARREGANDO) {
            registrar(Evento.CHEIA);
        }
        eraCheia = cheia;

        int limite = prefs.getInt("limite", 20);
        if (porcento > limite) baixaDesde = 0;
        else if (baixaDesde == 0) baixaDesde = relogio;
        // So conta se continuar baixa por 20 s: uma leitura isolada nao vale
        if (baixaDesde != 0 && relogio - baixaDesde >= 20000 && !avisouBaixa) {
            avisouBaixa = true;
            registrar(Evento.BAIXA);
        } else if (porcento > limite + 5) {
            avisouBaixa = false;
        }
    }

    private static void encerrarQueda() {
        emQueda = false;
        prefs.edit().putLong("quedaDesde", 0).apply();
    }

    private static void registrar(int tipo) {
        final long t = agora();
        final int mv = Math.round(volts * 1000);
        final Banco alvo = bancoReal;
        DADOS.execute(() -> {
            alvo.evento(t, tipo, mv);
            UI.post(() -> {
                versao++;
                avisarTodos();
            });
        });
        for (Ouvinte o : new ArrayList<>(OUVINTES)) o.evento(tipo);
    }

    /** Baixa o historico guardado no ESP32 (a cada 5 min, ou quando "jaAgora"). */
    static void sincronizar(boolean jaAgora) {
        final String ip = prefs.getString("ip", "");
        long relogio = SystemClock.elapsedRealtime();
        if (demo || sincronizando || ip.isEmpty() || (!jaAgora && relogio - ultimaSync < 300000)) return;
        sincronizando = true;
        ultimaSync = relogio;
        SYNC.execute(() -> {
            String texto;
            int novas = 0;
            try {
                long desde = prefs.getLong("espAte", 0);
                for (int volta = 0; volta < 60; volta++) {
                    String corpo = http("http://" + ip + "/historico?desde=" + desde
                            + "&agora=" + agora(), 8000);
                    List<long[]> linhas = new ArrayList<>();
                    int recebidas = 0;
                    long maisNova = desde, teto = agora() + 3600;
                    for (String l : corpo.split("\n")) {
                        String[] p = l.trim().split(",");
                        if (p.length != 4) continue;
                        recebidas++;
                        long[] n = {Long.parseLong(p[0]), Long.parseLong(p[1]),
                                Long.parseLong(p[2]), Long.parseLong(p[3])};
                        if (n[0] > teto) continue; // relogio errado
                        linhas.add(n);
                        maisNova = Math.max(maisNova, n[0]);
                    }
                    novas += bancoReal.importar(linhas);
                    if (maisNova == desde) break;
                    desde = maisNova;
                    prefs.edit().putLong("espAte", desde).apply();
                    if (recebidas < 500) break;
                }
                texto = "Hist\u00f3rico do ESP32 sincronizado \u00e0s "
                        + new SimpleDateFormat("HH:mm", Locale.getDefault()).format(new Date());
            } catch (Exception e) {
                texto = String.valueOf(e.getMessage()).contains("HTTP 404")
                        ? "O ESP32 est\u00e1 com o c\u00f3digo antigo. Grave o .ino novo para o hist\u00f3rico"
                        + " ser guardado mesmo com o app fechado."
                        : "N\u00e3o consegui baixar o hist\u00f3rico do ESP32 agora.";
            }
            final String mensagem = texto;
            final boolean mudou = novas > 0;
            UI.post(() -> {
                sincronizando = false;
                if (!demo) avisoSync = mensagem;
                if (mudou) versao++;
                avisarTodos();
            });
        });
    }

    /** Horas restantes estimadas a partir da capacidade e do consumo informados. */
    static float autonomiaHoras() {
        float ah = prefs.getInt("mah", 2500) / 1000f;
        float watts = prefs.getInt("watts", 8);
        // 3 celulas em serie x 3,7 V, com 85% de aproveitamento
        return ah * 11.1f * (porcento / 100f) * 0.85f / Math.max(1, watts);
    }

    /** Busca manual, usada em Ajustes. */
    static void procurar(final Retorno r) {
        REDE.execute(() -> {
            final String ip = buscarEsp();
            UI.post(() -> r.fim(ip));
        });
    }

    /** Pergunta pelo nobreak na rede toda; devolve o IP ou null. Roda fora da tela. */
    private static String buscarEsp() {
        try (DatagramSocket s = new DatagramSocket()) {
            s.setBroadcast(true);
            s.setSoTimeout(1500);
            byte[] pedido = "NOBREAK?".getBytes("UTF-8");
            enviar(s, pedido, "255.255.255.255");
            // Alguns roteadores bloqueiam broadcast: pergunta tambem a cada endereco
            Network rede = wifi;
            LinkProperties lp = rede == null ? null : cm.getLinkProperties(rede);
            if (lp != null) {
                for (LinkAddress a : lp.getLinkAddresses()) {
                    if (!(a.getAddress() instanceof Inet4Address)) continue;
                    byte[] b = a.getAddress().getAddress();
                    String base = (b[0] & 255) + "." + (b[1] & 255) + "." + (b[2] & 255) + ".";
                    for (int i = 1; i < 255; i++) enviar(s, pedido, base + i);
                }
            }
            long fim = SystemClock.elapsedRealtime() + 2500;
            while (SystemClock.elapsedRealtime() < fim) {
                DatagramPacket resp = new DatagramPacket(new byte[32], 32);
                s.receive(resp);
                if ("NOBREAK!".equals(new String(resp.getData(), 0, resp.getLength(), "UTF-8"))) {
                    return resp.getAddress().getHostAddress();
                }
            }
        } catch (Exception e) {
            // tempo esgotado ou falha de rede: nao encontrado
        }
        return null;
    }

    private static void enviar(DatagramSocket s, byte[] dados, String destino) {
        try {
            s.send(new DatagramPacket(dados, dados.length, InetAddress.getByName(destino), 4210));
        } catch (Exception e) {
            // um endereco que falha nao interrompe a busca
        }
    }

    private static String http(String endereco, int espera) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(endereco).openConnection();
        c.setConnectTimeout(2500);
        c.setReadTimeout(espera);
        try {
            if (c.getResponseCode() != 200) throw new Exception("HTTP " + c.getResponseCode());
            try (InputStream in = c.getInputStream()) {
                ByteArrayOutputStream s = new ByteArrayOutputStream();
                byte[] buf = new byte[2048];
                int n;
                while ((n = in.read(buf)) > 0) s.write(buf, 0, n);
                return s.toString("UTF-8");
            }
        } finally {
            c.disconnect();
        }
    }
}

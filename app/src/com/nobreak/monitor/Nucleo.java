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
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Leitura do ESP32 e historico, compartilhados pela tela e pelo servico. */
final class Nucleo {
    interface Ouvinte { void atualizou(); }
    interface Retorno { void fim(String resultado); }

    static final class Ponto {
        final long quando;
        final float volts;
        Ponto(long q, float v) { quando = q; volts = v; }
    }

    static final Handler UI = new Handler(Looper.getMainLooper());
    private static final ExecutorService REDE = Executors.newSingleThreadExecutor();
    private static final List<Ouvinte> OUVINTES = new ArrayList<>();

    static final List<Ponto> historico = new ArrayList<>(); // 1 h, um ponto a cada 10 s
    static SharedPreferences prefs;
    static boolean conectado, procurando;
    static float volts, celula;
    static int porcento;
    static long uptime, ultimaResposta;

    private static boolean rodando;
    private static ConnectivityManager cm;
    private static volatile Network wifi;
    private static int falhas;
    private static long ultimaBusca = -100000;

    static synchronized void iniciar(Context c) {
        if (prefs != null) return;
        Context app = c.getApplicationContext();
        prefs = app.getSharedPreferences("nobreak", Context.MODE_PRIVATE);
        ultimaResposta = SystemClock.elapsedRealtime();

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
        }
    }

    private static final Runnable consultar = new Runnable() {
        @Override public void run() {
            UI.removeCallbacks(this);
            final String ip = prefs.getString("ip", "");
            // Sem IP ou sem resposta: procura sozinho (menos vezes quando e so o servico)
            boolean telaAberta = false;
            for (Ouvinte o : OUVINTES) telaAberta |= o instanceof MainActivity;
            long agora = SystemClock.elapsedRealtime();
            final boolean buscar = wifi != null && (ip.isEmpty() || falhas >= 2)
                    && agora - ultimaBusca >= (telaAberta ? 10000 : 60000);
            if (buscar) {
                ultimaBusca = agora;
                procurando = true;
                for (Ouvinte o : new ArrayList<>(OUVINTES)) o.atualizou();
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
                        lido = new JSONObject(http("http://" + alvo + "/api"));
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
        conectado = j != null && j.has("tensao");
        falhas = conectado ? 0 : falhas + 1;
        if (conectado) {
            volts = (float) j.optDouble("tensao");
            celula = (float) j.optDouble("celula");
            uptime = j.optLong("uptime");
            ultimaResposta = SystemClock.elapsedRealtime();
            Status.atualizar();
            celula = volts / 3f;
            porcento = Detector.porcentagem(volts);
            int n = historico.size();
            if (n == 0 || ultimaResposta - historico.get(n - 1).quando >= 10000) {
                historico.add(new Ponto(ultimaResposta, volts));
            }
            while (!historico.isEmpty() && ultimaResposta - historico.get(0).quando > 3600000) {
                historico.remove(0);
            }
        }
        for (Ouvinte o : new ArrayList<>(OUVINTES)) o.atualizou();
        UI.removeCallbacks(consultar);
        if (rodando) UI.postDelayed(consultar, 2000);
    }

    /** Horas restantes estimadas a partir da capacidade e do consumo informados. */
    static float autonomiaHoras() {
        float ah = prefs.getInt("mah", 2500) / 1000f;
        float watts = prefs.getInt("watts", 8);
        // 3 celulas em serie x 3,7 V, com 85% de aproveitamento
        return ah * 11.1f * (porcento / 100f) * 0.85f / Math.max(1, watts);
    }

    /** Busca manual, usada em Configuracoes. */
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

    private static String http(String endereco) throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(endereco).openConnection();
        c.setConnectTimeout(2500);
        c.setReadTimeout(2500);
        try {
            if (c.getResponseCode() != 200) throw new Exception("HTTP " + c.getResponseCode());
            try (InputStream in = c.getInputStream()) {
                ByteArrayOutputStream s = new ByteArrayOutputStream();
                byte[] buf = new byte[512];
                int n;
                while ((n = in.read(buf)) > 0) s.write(buf, 0, n);
                return s.toString("UTF-8");
            }
        } finally {
            c.disconnect();
        }
    }
}

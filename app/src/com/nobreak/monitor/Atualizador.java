package com.nobreak.monitor;

import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Atualizacao pelo proprio app. Le um JSON publicado junto de cada versao, baixa o APK,
 * confere o SHA-256 e entrega ao instalador do Android, que so aceita a mesma assinatura.
 */
final class Atualizador {
    static final String ENDERECO =
            "https://github.com/morfylabs/energyflow/releases/latest/download/atualizacao.json";

    static final int PARADO = 0, PROCURANDO = 1, EM_DIA = 2, DISPONIVEL = 3, BAIXANDO = 4,
            INSTALANDO = 5, ERRO = 6;

    static int estado = PARADO, progresso;
    static String mensagem = "", nova = "", notas = "";
    static Runnable aoMudar;

    private static String urlApk, hash;
    private static final ExecutorService FILA = Executors.newSingleThreadExecutor();

    private static void mudar(int novoEstado, String texto) {
        Nucleo.UI.post(() -> {
            estado = novoEstado;
            mensagem = texto;
            if (aoMudar != null) aoMudar.run();
        });
    }

    private static PackageInfo instalado(Context c) {
        try {
            return c.getPackageManager().getPackageInfo(c.getPackageName(), 0);
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
    }

    static String versaoAtual(Context c) {
        return instalado(c).versionName;
    }

    @SuppressWarnings("deprecation")
    private static long codigoAtual(Context c) {
        PackageInfo i = instalado(c);
        return Build.VERSION.SDK_INT >= 28 ? i.getLongVersionCode() : i.versionCode;
    }

    static String endereco(SharedPreferences prefs) {
        String u = prefs.getString("url_atualizacao", "").trim();
        return u.isEmpty() ? ENDERECO : u;
    }

    private static HttpURLConnection abrir(String endereco) throws Exception {
        if (!endereco.startsWith("https://")) throw new Exception("o endere\u00e7o precisa ser https");
        HttpURLConnection c = (HttpURLConnection) new URL(endereco).openConnection();
        c.setConnectTimeout(8000);
        c.setReadTimeout(20000);
        c.setUseCaches(false);
        int codigo = c.getResponseCode();
        if (codigo == 404) throw new Exception("404");
        if (codigo != 200) throw new Exception("o servidor respondeu " + codigo);
        return c;
    }

    static void procurar(Context contexto) {
        if (estado == PROCURANDO || estado == BAIXANDO) return;
        final Context app = contexto.getApplicationContext();
        final String endereco = endereco(Nucleo.prefs);
        estado = PROCURANDO;
        mudar(PROCURANDO, "Procurando...");
        FILA.execute(() -> {
            try {
                HttpURLConnection c = abrir(endereco);
                ByteArrayOutputStream s = new ByteArrayOutputStream();
                try (InputStream in = c.getInputStream()) {
                    byte[] b = new byte[4096];
                    int n;
                    while ((n = in.read(b)) > 0 && s.size() < 100000) s.write(b, 0, n);
                }
                JSONObject j = new JSONObject(s.toString("UTF-8"));
                long codigo = j.getLong("versionCode");
                nova = j.getString("versionName");
                notas = j.optString("notas");
                urlApk = new URL(new URL(endereco), j.getString("apk")).toString();
                hash = j.getString("sha256");
                Nucleo.prefs.edit().putLong("atualizacaoVista", System.currentTimeMillis()).apply();
                if (codigo > codigoAtual(app)) mudar(DISPONIVEL, "Vers\u00e3o " + nova + " dispon\u00edvel");
                else mudar(EM_DIA, "Voc\u00ea j\u00e1 est\u00e1 na vers\u00e3o mais nova");
            } catch (Exception e) {
                mudar(ERRO, "404".equals(e.getMessage()) ? "Nenhuma atualiza\u00e7\u00e3o publicada ainda"
                        : "N\u00e3o consegui procurar. Confira a internet. (" + e.getMessage() + ")");
            }
        });
    }

    static void instalar(Context contexto) {
        if (urlApk == null || estado == BAIXANDO) return;
        final Context app = contexto.getApplicationContext();
        if (Build.VERSION.SDK_INT >= 26 && !app.getPackageManager().canRequestPackageInstalls()) {
            mudar(DISPONIVEL, "Permita instalar por este app e toque de novo");
            contexto.startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:" + app.getPackageName())));
            return;
        }
        estado = BAIXANDO;
        progresso = 0;
        mudar(BAIXANDO, "Baixando...");
        FILA.execute(() -> {
            File apk = new File(app.getCacheDir(), "atualizacao.apk");
            try {
                MessageDigest sha = MessageDigest.getInstance("SHA-256");
                HttpURLConnection c = abrir(urlApk);
                long total = c.getContentLength(), lido = 0;
                try (InputStream in = c.getInputStream(); OutputStream o = new FileOutputStream(apk)) {
                    byte[] b = new byte[8192];
                    int n;
                    while ((n = in.read(b)) > 0) {
                        o.write(b, 0, n);
                        sha.update(b, 0, n);
                        lido += n;
                        if (lido > 50_000_000) throw new Exception("arquivo grande demais");
                        int p = total > 0 ? (int) (lido * 100 / total) : 0;
                        if (p != progresso) {
                            progresso = p;
                            mudar(BAIXANDO, "Baixando... " + p + "%");
                        }
                    }
                }
                StringBuilder h = new StringBuilder();
                for (byte x : sha.digest()) h.append(String.format("%02x", x));
                if (!h.toString().equalsIgnoreCase(hash)) {
                    throw new Exception("o arquivo baixado n\u00e3o confere (SHA-256)");
                }
                entregar(app, apk);
                mudar(INSTALANDO, "Confirme a instala\u00e7\u00e3o na janela do Android");
            } catch (Exception e) {
                mudar(ERRO, "Falhou: " + e.getMessage());
            } finally {
                apk.delete();
            }
        });
    }

    private static void entregar(Context app, File apk) throws Exception {
        PackageInstaller instalador = app.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(app.getPackageName());
        int id = instalador.createSession(params);
        try (PackageInstaller.Session s = instalador.openSession(id)) {
            try (InputStream in = new FileInputStream(apk);
                 OutputStream o = s.openWrite("app.apk", 0, apk.length())) {
                byte[] b = new byte[65536];
                int n;
                while ((n = in.read(b)) > 0) o.write(b, 0, n);
                s.fsync(o);
            }
            int flags = PendingIntent.FLAG_UPDATE_CURRENT
                    | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            s.commit(PendingIntent.getBroadcast(app, id,
                    new Intent(app, InstalacaoReceiver.class), flags).getIntentSender());
        }
    }

    /** Resposta do instalador do Android. */
    static void resultado(int status, String detalhe) {
        if (status == PackageInstaller.STATUS_SUCCESS) {
            mudar(EM_DIA, "Atualizado!");
        } else if (status == PackageInstaller.STATUS_FAILURE_ABORTED) {
            mudar(DISPONIVEL, "Instala\u00e7\u00e3o cancelada");
        } else if (status == PackageInstaller.STATUS_FAILURE_CONFLICT
                || status == PackageInstaller.STATUS_FAILURE_INCOMPATIBLE) {
            mudar(ERRO, "A assinatura da nova vers\u00e3o \u00e9 diferente. " + detalhe);
        } else {
            mudar(ERRO, "O Android n\u00e3o instalou: " + detalhe);
        }
    }
}

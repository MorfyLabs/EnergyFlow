package com.nobreak.monitor;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;
import android.os.SystemClock;

import java.util.Locale;

/** Vigia a bateria em segundo plano e avisa quando precisa. */
public class MonitorService extends Service implements Nucleo.Ouvinte {
    private NotificationManager avisos;
    private PowerManager.WakeLock trava;
    private boolean avisouBaixa, avisouSemSinal;
    private String ultimoTexto = "";
    private int ultimoModo = Status.INDEFINIDO;
    private Boolean eraCheia;
    private boolean emQueda;
    private long baixaDesde; // desde quando a leitura esta abaixo do limite

    @Override
    public void onCreate() {
        super.onCreate();
        Nucleo.iniciar(this);
        avisos = getSystemService(NotificationManager.class);
        if (Build.VERSION.SDK_INT >= 26) {
            avisos.createNotificationChannel(new NotificationChannel(
                    "status", "Monitoramento", NotificationManager.IMPORTANCE_LOW));
            avisos.createNotificationChannel(new NotificationChannel(
                    "alerta", "Alertas", NotificationManager.IMPORTANCE_HIGH));
        }
        startForeground(1, montar("status", "Nobreak", "Monitorando...", true));
        trava = getSystemService(PowerManager.class)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "nobreak:monitor");
        trava.acquire();
        ultimoModo = Status.modo;
        Nucleo.observar(this);
    }

    private Notification montar(String canal, String titulo, String texto, boolean fixa) {
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, canal)
                : new Notification.Builder(this);
        if (Build.VERSION.SDK_INT < 26 && !fixa) {
            b.setDefaults(Notification.DEFAULT_ALL).setPriority(Notification.PRIORITY_HIGH);
        }
        return b.setSmallIcon(R.drawable.ic_aviso)
                .setContentTitle(titulo)
                .setContentText(texto)
                .setOngoing(fixa)
                .setOnlyAlertOnce(fixa)
                .setContentIntent(PendingIntent.getActivity(this, 0,
                        new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE))
                .build();
    }

    @Override
    public void atualizou() {
        int limite = Nucleo.prefs.getInt("limite", 20);
        String texto = Nucleo.conectado
                ? String.format(Locale.getDefault(), "%d%%  \u2022  %.2f V  \u2022  %s",
                Nucleo.porcento, Nucleo.volts, Status.nome())
                : "Sem conex\u00e3o com o ESP32";
        if (!texto.equals(ultimoTexto)) {
            ultimoTexto = texto;
            avisos.notify(1, montar("status", "Nobreak", texto, true));
        }
        if (Nucleo.conectado) {
            avisouSemSinal = false;
            // Avisa so nas mudancas, nunca no estado encontrado ao ligar
            int modo = Status.modo;
            if (modo != ultimoModo && modo == Status.DESCARREGANDO) {
                emQueda = true;
                avisos.notify(4, montar("alerta", "Poss\u00edvel falta de energia",
                        "O roteador parece estar na bateria: " + Nucleo.porcento + "%", false));
            } else if (emQueda && (modo == Status.CARREGANDO || Status.cheia())) {
                emQueda = false;
                avisos.notify(4, montar("alerta", "Energia voltou",
                        "A bateria parece estar carregando", false));
            }
            ultimoModo = modo;
            boolean cheia = Status.cheia();
            if (cheia && Boolean.FALSE.equals(eraCheia) && modo == Status.CARREGANDO) {
                avisos.notify(5, montar("alerta", "Bateria carregada", "Carga completa", false));
            }
            eraCheia = cheia;
            long agora = SystemClock.elapsedRealtime();
            if (Nucleo.porcento > limite) baixaDesde = 0;
            else if (baixaDesde == 0) baixaDesde = agora;
            // So avisa se continuar baixa por 20 s: uma leitura isolada nao conta
            if (baixaDesde != 0 && agora - baixaDesde >= 20000 && !avisouBaixa) {
                avisouBaixa = true;
                avisos.notify(2, montar("alerta", "Bateria baixa",
                        "Restam " + Nucleo.porcento + "% no nobreak", false));
            } else if (Nucleo.porcento > limite + 5) {
                avisouBaixa = false;
            }
        } else if (!avisouSemSinal && !Nucleo.prefs.getString("ip", "").isEmpty()
                && SystemClock.elapsedRealtime() - Nucleo.ultimaResposta > 90000) {
            avisouSemSinal = true;
            avisos.notify(3, montar("alerta", "Nobreak sem sinal",
                    "Ele desligou ou voc\u00ea saiu do Wi-Fi de casa", false));
        }
    }

    @Override
    public int onStartCommand(Intent i, int flags, int id) {
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        Nucleo.esquecer(this);
        if (trava != null && trava.isHeld()) trava.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent i) {
        return null;
    }
}

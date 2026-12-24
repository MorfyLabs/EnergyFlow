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

import java.util.Locale;

/** Vigia a bateria em segundo plano e avisa quando precisa. */
public class MonitorService extends Service implements Nucleo.Ouvinte {
    private NotificationManager avisos;
    private PowerManager.WakeLock trava;
    private String ultimoTexto = "";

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
        String texto = Nucleo.demo ? "Demonstra\u00e7\u00e3o ligada: alertas reais pausados"
                : Nucleo.conectado
                ? String.format(Locale.getDefault(), "%d%%  \u2022  %.2f V  \u2022  %s",
                Nucleo.porcento, Nucleo.volts, Status.nome())
                : "Sem conex\u00e3o com o ESP32";
        if (!texto.equals(ultimoTexto)) {
            ultimoTexto = texto;
            avisos.notify(1, montar("status", "Nobreak", texto, true));
        }
    }

    private void alertar(String chave, int id, String titulo, String texto) {
        if (Nucleo.prefs.getBoolean(chave, true)) {
            avisos.notify(id, montar("alerta", titulo, texto, false));
        }
    }

    @Override
    public void evento(int tipo) {
        if (tipo == Evento.QUEDA) {
            alertar("av_energia", 4, "Poss\u00edvel falta de energia",
                    "O roteador parece estar na bateria: " + Nucleo.porcento + "%");
        } else if (tipo == Evento.VOLTOU) {
            alertar("av_energia", 4, "Energia voltou", "A bateria parece estar carregando");
        } else if (tipo == Evento.CHEIA) {
            alertar("av_cheia", 5, "Bateria carregada", "Carga completa");
        } else if (tipo == Evento.BAIXA) {
            alertar("av_baixa", 2, "Bateria baixa", "Restam " + Nucleo.porcento + "% no nobreak");
        } else if (tipo == Evento.SEM_SINAL) {
            alertar("av_sinal", 3, "Nobreak sem sinal",
                    "Ele desligou ou voc\u00ea saiu do Wi-Fi de casa");
        } else if (tipo == Evento.SINAL) {
            avisos.cancel(3);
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

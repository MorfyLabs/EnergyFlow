package com.nobreak.monitor;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Build;

/** Volta a vigiar depois que o celular reinicia ou o app e atualizado. */
public class ReinicioReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        String acao = i.getAction();
        if (!Intent.ACTION_BOOT_COMPLETED.equals(acao)
                && !Intent.ACTION_MY_PACKAGE_REPLACED.equals(acao)) return;
        Nucleo.iniciar(c);
        if (!Nucleo.prefs.getBoolean("vigiar", false)) return;
        Intent servico = new Intent(c, MonitorService.class);
        if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(servico);
        else c.startService(servico);
    }
}

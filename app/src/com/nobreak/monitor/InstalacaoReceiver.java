package com.nobreak.monitor;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/** Recebe o andamento da instalacao e abre a tela de confirmacao do Android. */
public class InstalacaoReceiver extends BroadcastReceiver {
    @Override
    @SuppressWarnings("deprecation")
    public void onReceive(Context c, Intent i) {
        int status = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent confirmar = i.getParcelableExtra(Intent.EXTRA_INTENT);
            if (confirmar != null) {
                c.startActivity(confirmar.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            }
            return;
        }
        Atualizador.resultado(status, i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
    }
}

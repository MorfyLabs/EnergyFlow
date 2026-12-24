package com.nobreak.monitor;

import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.sqlite.SQLiteDatabase;
import android.database.sqlite.SQLiteOpenHelper;

import java.io.IOException;
import java.io.Writer;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/** Historico guardado no celular: uma linha por minuto (ou 5 min, vinda do ESP32). */
final class Banco extends SQLiteOpenHelper {
    static final class Ponto {
        final long t;
        final int med, min, max; // milivolts

        Ponto(long t, int med, int min, int max) {
            this.t = t;
            this.med = med;
            this.min = min;
            this.max = max;
        }
    }

    Banco(Context c, String arquivo) {
        super(c, arquivo, null, 1);
    }

    @Override
    public void onCreate(SQLiteDatabase db) {
        db.execSQL("CREATE TABLE amostras(t INTEGER PRIMARY KEY, med INTEGER NOT NULL,"
                + " min INTEGER NOT NULL, max INTEGER NOT NULL)");
        db.execSQL("CREATE TABLE eventos(id INTEGER PRIMARY KEY AUTOINCREMENT,"
                + " t INTEGER NOT NULL, tipo INTEGER NOT NULL, mv INTEGER NOT NULL)");
    }

    @Override
    public void onUpgrade(SQLiteDatabase db, int de, int para) {
        // primeira versao do banco
    }

    private static ContentValues linha(long t, int med, int min, int max) {
        ContentValues v = new ContentValues();
        v.put("t", t);
        v.put("med", med);
        v.put("min", min);
        v.put("max", max);
        return v;
    }

    void gravar(long t, int med, int min, int max) {
        getWritableDatabase().insertWithOnConflict("amostras", null, linha(t, med, min, max),
                SQLiteDatabase.CONFLICT_REPLACE);
    }

    /** Linhas {t, med, min, max} do ESP32; o que o celular ja mediu nao e sobrescrito. */
    int importar(List<long[]> linhas) {
        SQLiteDatabase db = getWritableDatabase();
        int novas = 0;
        db.beginTransaction();
        try {
            for (long[] l : linhas) {
                if (db.insertWithOnConflict("amostras", null,
                        linha(l[0], (int) l[1], (int) l[2], (int) l[3]),
                        SQLiteDatabase.CONFLICT_IGNORE) != -1) {
                    novas++;
                }
            }
            db.setTransactionSuccessful();
        } finally {
            db.endTransaction();
        }
        return novas;
    }

    void evento(long t, int tipo, int mv) {
        ContentValues v = new ContentValues();
        v.put("t", t);
        v.put("tipo", tipo);
        v.put("mv", mv);
        getWritableDatabase().insert("eventos", null, v);
    }

    /** Media, minima e maxima por grupo de segundos, alinhado ao relogio local. */
    List<Ponto> agrupado(long de, long ate, long grupo, long fuso) {
        String sql = String.format(Locale.US,
                "SELECT ((t+(%1$d))/%2$d)*%2$d-(%1$d), AVG(med), MIN(min), MAX(max) FROM amostras"
                        + " WHERE t>=%3$d AND t<%4$d GROUP BY (t+(%1$d))/%2$d ORDER BY 1",
                fuso, grupo, de, ate);
        List<Ponto> r = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery(sql, null)) {
            while (c.moveToNext()) {
                r.add(new Ponto(c.getLong(0), (int) Math.round(c.getDouble(1)), c.getInt(2), c.getInt(3)));
            }
        }
        return r;
    }

    private long numero(String sql, long padrao) {
        try (Cursor c = getReadableDatabase().rawQuery(sql, null)) {
            return c.moveToFirst() && !c.isNull(0) ? c.getLong(0) : padrao;
        }
    }

    /** Hora da amostra mais antiga, ou -1 se ainda nao ha nenhuma. */
    long primeiro() {
        return numero("SELECT MIN(t) FROM amostras", -1);
    }

    /** Primeira amostra a partir de "de", ou -1. */
    long primeiroDesde(long de) {
        return numero("SELECT MIN(t) FROM amostras WHERE t>=" + de, -1);
    }

    /** Ultima amostra antes de "ate", ou -1. */
    long ultimoAntes(long ate) {
        return numero("SELECT MAX(t) FROM amostras WHERE t<" + ate, -1);
    }

    long quantidade() {
        return numero("SELECT COUNT(*) FROM amostras", 0);
    }

    private List<Evento> ler(String sql) {
        List<Evento> r = new ArrayList<>();
        try (Cursor c = getReadableDatabase().rawQuery(sql, null)) {
            while (c.moveToNext()) r.add(new Evento(c.getLong(0), c.getInt(1), c.getInt(2)));
        }
        return r;
    }

    /** Eventos a partir de "de", do mais antigo para o mais novo. */
    List<Evento> eventosDesde(long de) {
        return ler("SELECT t,tipo,mv FROM eventos WHERE t>=" + de + " ORDER BY t,id");
    }

    /** Os ultimos "quantos" eventos, do mais antigo para o mais novo. */
    List<Evento> ultimosEventos(int quantos) {
        List<Evento> r = ler("SELECT t,tipo,mv FROM eventos ORDER BY t DESC,id DESC LIMIT " + quantos);
        Collections.reverse(r);
        return r;
    }

    void exportar(Writer w) throws IOException {
        SimpleDateFormat f = new SimpleDateFormat("dd/MM/yyyy HH:mm", Locale.US);
        Locale br = new Locale("pt", "BR");
        w.write("data_hora;tensao_media;tensao_min;tensao_max;carga_percentual\n");
        try (Cursor c = getReadableDatabase().rawQuery(
                "SELECT t,med,min,max FROM amostras ORDER BY t", null)) {
            while (c.moveToNext()) {
                float med = c.getInt(1) / 1000f;
                w.write(String.format(br, "%s;%.2f;%.2f;%.2f;%d\n",
                        f.format(new Date(c.getLong(0) * 1000)), med, c.getInt(2) / 1000f,
                        c.getInt(3) / 1000f, Detector.porcentagem(med)));
            }
        }
    }

    void apagarEventos() {
        getWritableDatabase().delete("eventos", null, null);
    }

    void apagarHistorico() {
        getWritableDatabase().delete("amostras", null, null);
    }

    void limparAntigos() {
        long corte = System.currentTimeMillis() / 1000 - 400 * Eixo.DIA;
        getWritableDatabase().delete("amostras", "t<" + corte, null);
        getWritableDatabase().delete("eventos", "t<" + corte, null);
    }
}

//! Histórico no computador: uma linha por minuto (ou 5 min, vinda do ESP32).
//! Mesmo arquivo e mesmas tabelas da versão anterior.

use std::fmt::Write;
use std::path::Path;

use chrono::{Local, TimeZone};
use rusqlite::{params, Connection, Result};

use super::detector::porcentagem;
use super::eixo::DIA;
use super::eventos::Evento;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ponto {
    pub t: i64,
    pub med: i64, // milivolts
    pub min: i64,
    pub max: i64,
}

fn br(mv: i64) -> String {
    format!("{:.2}", mv as f64 / 1000.0).replace('.', ",")
}

pub struct Banco {
    db: Connection,
}

impl Banco {
    pub fn abrir(caminho: &Path) -> Result<Banco> {
        Banco::preparar(Connection::open(caminho)?)
    }

    /// Só na memória, para os dados de exemplo e os testes.
    pub fn memoria() -> Result<Banco> {
        Banco::preparar(Connection::open_in_memory()?)
    }

    fn preparar(db: Connection) -> Result<Banco> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS amostras(t INTEGER PRIMARY KEY,
                med INTEGER NOT NULL, min INTEGER NOT NULL, max INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS eventos(id INTEGER PRIMARY KEY AUTOINCREMENT,
                t INTEGER NOT NULL, tipo INTEGER NOT NULL, mv INTEGER NOT NULL);",
        )?;
        Ok(Banco { db })
    }

    pub fn gravar(&self, t: i64, med: i64, menor: i64, maior: i64) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO amostras VALUES(?,?,?,?)", params![t, med, menor, maior])?;
        Ok(())
    }

    /// Linhas do ESP32; o que o computador já mediu não é sobrescrito.
    pub fn importar(&mut self, linhas: &[(i64, i64, i64, i64)]) -> Result<usize> {
        let tx = self.db.transaction()?;
        let mut novas = 0;
        {
            let mut s = tx.prepare("INSERT OR IGNORE INTO amostras VALUES(?,?,?,?)")?;
            for l in linhas {
                novas += s.execute(params![l.0, l.1, l.2, l.3])?;
            }
        }
        tx.commit()?;
        Ok(novas)
    }

    pub fn evento(&self, e: Evento) -> Result<()> {
        self.db.execute("INSERT INTO eventos(t,tipo,mv) VALUES(?,?,?)", params![e.t, e.tipo, e.mv])?;
        Ok(())
    }

    fn pontos(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Ponto>> {
        let mut s = self.db.prepare_cached(sql)?;
        let r = s.query_map(args, |l| {
            Ok(Ponto { t: l.get(0)?, med: (l.get::<_, f64>(1)? + 0.5) as i64, min: l.get(2)?, max: l.get(3)? })
        })?;
        r.collect()
    }

    /// Média, mínima e máxima por grupo de segundos, alinhado ao relógio local.
    pub fn agrupado(&self, de: i64, ate: i64, grupo: i64, fuso: i64) -> Result<Vec<Ponto>> {
        self.pontos(
            "SELECT ((t+?1)/?2)*?2-?1, AVG(med), MIN(min), MAX(max) FROM amostras
             WHERE t>=?3 AND t<?4 GROUP BY (t+?1)/?2 ORDER BY 1",
            params![fuso, grupo, de, ate],
        )
    }

    pub fn amostras(&self, de: i64) -> Result<Vec<Ponto>> {
        self.pontos("SELECT t,med,min,max FROM amostras WHERE t>=? ORDER BY t", params![de])
    }

    pub fn primeiro(&self, de: i64) -> Result<Option<i64>> {
        self.db.query_row("SELECT MIN(t) FROM amostras WHERE t>=?", params![de], |l| l.get(0))
    }

    pub fn quantidade(&self) -> Result<i64> {
        self.db.query_row("SELECT COUNT(*) FROM amostras", [], |l| l.get(0))
    }

    fn lista(&self, sql: &str, arg: i64) -> Result<Vec<Evento>> {
        let mut s = self.db.prepare_cached(sql)?;
        let r = s.query_map(params![arg], |l| Ok(Evento { t: l.get(0)?, tipo: l.get(1)?, mv: l.get(2)? }))?;
        r.collect()
    }

    pub fn eventos_desde(&self, de: i64) -> Result<Vec<Evento>> {
        self.lista("SELECT t,tipo,mv FROM eventos WHERE t>=? ORDER BY t,id", de)
    }

    pub fn ultimos_eventos(&self, quantos: i64) -> Result<Vec<Evento>> {
        let mut r = self.lista("SELECT t,tipo,mv FROM eventos ORDER BY t DESC,id DESC LIMIT ?", quantos)?;
        r.reverse();
        Ok(r)
    }

    /// A planilha (CSV com ';' e vírgula decimal, como o Excel em português espera).
    pub fn exportar(&self) -> Result<String> {
        let mut s = String::from("data_hora;tensao_media;tensao_min;tensao_max;carga_percentual\n");
        for p in self.amostras(0)? {
            let quando = Local.timestamp_opt(p.t, 0).single().map(|d| d.format("%d/%m/%Y %H:%M").to_string());
            let _ = writeln!(s, "{};{};{};{};{}", quando.unwrap_or_default(), br(p.med), br(p.min), br(p.max),
                porcentagem(p.med as f64 / 1000.0));
        }
        Ok(s)
    }

    pub fn apagar_eventos(&self) -> Result<()> {
        self.db.execute("DELETE FROM eventos", [])?;
        Ok(())
    }

    pub fn apagar_historico(&self) -> Result<()> {
        self.db.execute("DELETE FROM amostras", [])?;
        Ok(())
    }

    pub fn limpar_antigos(&self, agora: i64) -> Result<()> {
        let corte = agora - 400 * DIA;
        self.db.execute("DELETE FROM amostras WHERE t<?", params![corte])?;
        self.db.execute("DELETE FROM eventos WHERE t<?", params![corte])?;
        Ok(())
    }
}

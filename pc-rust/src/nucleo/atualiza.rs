//! Atualização pelo próprio programa: lê um JSON publicado junto da versão, baixa o
//! instalador e confere o SHA-256 antes de abrir. O HTTPS usa o do próprio Windows.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sha2::{Digest, Sha256};

pub const ENDERECO: &str = "https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/atualizacao-pc.json";
const PERMITIDO: &str = "https://github.com/morfylabs/energyflow/releases/";

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Versao {
    pub versao: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub notas: String,
}

fn numeros(versao: &str) -> Option<Vec<u32>> {
    versao.split('.').map(|p| p.parse().ok()).collect()
}

/// A versão nova, ou `None` se esta já é a mais recente.
pub fn interpretar(corpo: &str, atual: &str) -> Result<Option<Versao>, String> {
    let mut nova: Versao = serde_json::from_str(corpo.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    nova.sha256 = nova.sha256.to_lowercase();
    let (Some(n), Some(a)) = (numeros(&nova.versao), numeros(atual)) else {
        return Err("arquivo de atualização inesperado".into());
    };
    if !nova.url.to_lowercase().starts_with(PERMITIDO) || nova.sha256.len() != 64 {
        return Err("arquivo de atualização inesperado".into());
    }
    Ok((n > a).then_some(nova))
}

pub fn agente() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|e| e.to_string())?;
    Ok(ureq::AgentBuilder::new().tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).build())
}

pub fn procurar(atual: &str) -> Result<Option<Versao>, String> {
    match agente()?.get(ENDERECO).call() {
        // a última publicação não traz o programa de computador
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(e.to_string()),
        Ok(r) => interpretar(&r.into_string().map_err(|e| e.to_string())?, atual),
    }
}

pub fn baixar(nova: &Versao, pasta: &Path, mut progresso: impl FnMut(u64)) -> Result<PathBuf, String> {
    let erro = |e: std::io::Error| e.to_string();
    let destino = pasta.join("EnergyFlow-Setup.exe");
    let r = agente()?.get(&nova.url).call().map_err(|e| e.to_string())?;
    let total: u64 = r.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut origem = r.into_reader().take(200_000_000);
    let mut saida = std::fs::File::create(&destino).map_err(erro)?;
    let (mut conta, mut feito, mut bloco) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let n = origem.read(&mut bloco).map_err(erro)?;
        if n == 0 {
            break;
        }
        saida.write_all(&bloco[..n]).map_err(erro)?;
        conta.update(&bloco[..n]);
        feito += n as u64;
        if total > 0 {
            progresso(feito * 100 / total);
        }
    }
    drop(saida);
    let soma: String = conta.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if soma != nova.sha256 {
        let _ = std::fs::remove_file(&destino);
        return Err("o arquivo baixado veio diferente do publicado".into());
    }
    Ok(destino)
}

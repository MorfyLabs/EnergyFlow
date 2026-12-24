//! Confere pela internet de verdade o caminho da atualização: HTTPS, redirecionamento,
//! download e SHA-256. `-- --exigir` falha se não houver versão do computador publicada.

use energyflow::nucleo::atualiza;

fn main() -> Result<(), String> {
    let android = "https://github.com/MorfyLabs/EnergyFlow/releases/latest/download/atualizacao.json";
    let corpo = atualiza::agente()?.get(android).call().map_err(|e| e.to_string())?.into_string()
        .map_err(|e| e.to_string())?;
    println!("baixou o arquivo do Android: {} bytes", corpo.len());
    match atualiza::procurar("0.0.1")? {
        Some(v) => {
            let onde = atualiza::baixar(&v, &std::env::temp_dir(), |_| {})?;
            println!("versão {} baixada e conferida em {}", v.versao, onde.display());
        }
        None if std::env::args().any(|a| a == "--exigir") => return Err("não há versão publicada".into()),
        None => println!("ainda não há versão do computador publicada"),
    }
    Ok(())
}

use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=recursos");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // o .rc é montado aqui com a versão do Cargo.toml dentro
    let versao = env::var("CARGO_PKG_VERSION").expect("versão");
    let pasta = env::current_dir().expect("pasta").join("recursos").display().to_string().replace('\\', "/");
    let rc = fs::read_to_string("recursos/energyflow.rc")
        .expect("recursos/energyflow.rc")
        .replace("@NUMEROS@", &(versao.replace('.', ",") + ",0"))
        .replace("@VERSAO@", &versao)
        .replace("@PASTA@", &pasta);
    let pronto = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("energyflow.rc");
    fs::write(&pronto, rc).expect("gravar o .rc");
    embed_resource::compile(pronto, embed_resource::NONE).manifest_required().expect("ícone e manifesto");
}

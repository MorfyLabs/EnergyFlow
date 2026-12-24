"""Gera TERCEIROS.txt com as licenças das bibliotecas que vão dentro do programa.
Uso (na pasta pc-rust): python instalador/gerar_terceiros.py"""
import json, pathlib, subprocess

dados = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1",
                                            "--filter-platform", "x86_64-pc-windows-msvc"]))
pacotes = {p["id"]: p for p in dados["packages"]}
nos = {n["id"]: n for n in dados["resolve"]["nodes"]}
raiz = dados["resolve"]["root"]
vistos, fila = set(), [raiz]
while fila:
    for d in nos[fila.pop()]["deps"]:
        # só o que entra no programa: nada de testes nem de ferramentas de compilação
        if d["pkg"] not in vistos and any(k["kind"] is None for k in d["dep_kinds"]):
            vistos.add(d["pkg"])
            if not any("proc-macro" in t["kind"] for t in pacotes[d["pkg"]]["targets"]):
                fila.append(d["pkg"])

linhas = ["EnergyFlow para Windows usa:", "",
          "- Fonte Outfit (SIL Open Font License 1.1): https://github.com/Outfitio/Outfit-Fonts",
          "- SQLite (domínio público): https://sqlite.org/copyright.html",
          "- Biblioteca padrão do Rust (MIT ou Apache-2.0): https://www.rust-lang.org", ""]
textos = {}
for p in sorted((pacotes[i] for i in vistos), key=lambda p: p["name"]):
    if any("proc-macro" in t["kind"] for t in p["targets"]):
        continue
    licenca = p["license"] or "ver o arquivo de licença"
    assert "GPL" not in licenca.replace("LGPL", "GPL") or " OR " in licenca, (p["name"], licenca)
    nome = f'{p["name"]} {p["version"]}'
    linhas.append(f'- {nome} ({licenca}): {p["repository"] or "https://crates.io/crates/" + p["name"]}')
    for f in sorted(pathlib.Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")):
            textos.setdefault(f.read_text(encoding="utf-8", errors="replace").strip(), []).append(nome)
for texto, quem in textos.items():
    linhas += ["", "=" * 70, "Vale para: " + ", ".join(dict.fromkeys(quem)), "=" * 70, texto]
fonte = pathlib.Path(__file__).resolve().parents[2] / "app/assets/fontes/OFL.txt"
linhas += ["", "=" * 70, "Vale para: fonte Outfit", "=" * 70, fonte.read_text(encoding="utf-8").strip()]
destino = pathlib.Path(__file__).with_name("TERCEIROS.txt")
destino.write_text("\n".join(linhas) + "\n", encoding="utf-8")
print(len(vistos), "bibliotecas ->", destino)

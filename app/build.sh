#!/usr/bin/env bash
# Compila e assina o app. Precisa do JDK 17+, das build-tools 34 e do android.jar (API 34).
#   ANDROID_BT=.../build-tools/34.0.0  ANDROID_JAR=.../platforms/android-34/android.jar
#   NOBREAK_KEYSTORE=.../nobreak-release.p12  NOBREAK_SENHA=...  ./build.sh "o que mudou"
# Saida em app/saida/: Nobreak.apk e atualizacao.json (os dois vao juntos na release).
set -euo pipefail
cd "$(dirname "$0")"
: "${ANDROID_BT:?}" "${ANDROID_JAR:?}" "${NOBREAK_KEYSTORE:?}" "${NOBREAK_SENHA:?}"
export NOBREAK_SENHA
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
mkdir -p "$T/gen" "$T/classes" saida

"$ANDROID_BT/aapt2" compile --dir res -o "$T/res.zip"
"$ANDROID_BT/aapt2" link -I "$ANDROID_JAR" --manifest AndroidManifest.xml -A assets \
    --java "$T/gen" -o "$T/base.apk" "$T/res.zip"
javac -nowarn -encoding UTF-8 -source 8 -target 8 -classpath "$ANDROID_JAR" -d "$T/classes" \
    src/com/nobreak/monitor/*.java "$T/gen/com/nobreak/monitor/R.java"
"$ANDROID_BT/d8" --release --min-api 24 --lib "$ANDROID_JAR" --output "$T" \
    $(find "$T/classes" -name '*.class')
(cd "$T" && zip -q base.apk classes.dex)
"$ANDROID_BT/zipalign" -f -p 4 "$T/base.apk" "$T/alinhado.apk"
"$ANDROID_BT/apksigner" sign --ks "$NOBREAK_KEYSTORE" --ks-key-alias nobreak \
    --ks-pass env:NOBREAK_SENHA --key-pass env:NOBREAK_SENHA --out saida/Nobreak.apk "$T/alinhado.apk"
rm -f saida/Nobreak.apk.idsig
"$ANDROID_BT/apksigner" verify saida/Nobreak.apk

python3 - "${1:-Melhorias}" <<'PY'
import hashlib, json, re, sys
m = open('AndroidManifest.xml', encoding='utf-8').read()
info = {
    "versionCode": int(re.search(r'versionCode="(\d+)"', m).group(1)),
    "versionName": re.search(r'versionName="([^"]+)"', m).group(1),
    "apk": "Nobreak.apk",
    "sha256": hashlib.sha256(open('saida/Nobreak.apk', 'rb').read()).hexdigest(),
    "notas": sys.argv[1],
}
json.dump(info, open('saida/atualizacao.json', 'w', encoding='utf-8'), ensure_ascii=False, indent=2)
print(json.dumps(info, ensure_ascii=False))
PY

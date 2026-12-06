#!/usr/bin/env bash
set -euo pipefail
umask 022
cd -- "$(dirname -- "$0")/.."
if [[ $(uname -s) != Linux || $(uname -m) != x86_64 ]]; then
  printf '%s\n' 'Este empaquetador se verificó para Linux x86_64.' >&2; exit 1
fi
for required in runtime/libpdfium.so runtime/tesseract runtime/tessdata/spa.traineddata runtime/lib/libtesseract.so.5.5; do
  if [[ ! -f "$required" ]]; then printf 'Falta el archivo de ejecución: %s\n' "$required" >&2; exit 1; fi
done
metadata=$(cargo metadata --no-deps --locked --format-version 1)
version=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["packages"][0]["version"])' <<< "$metadata")
target=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' <<< "$metadata")
name=Pliego-$version-Fedora-x86_64
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/$name" dist
cargo build --locked --release
test_binary=$(cargo test --release --locked --no-run --message-format=json | python3 -c 'import json,sys; paths=[x["executable"] for s in sys.stdin for x in [json.loads(s)] if x.get("reason")=="compiler-artifact" and x.get("target",{}).get("name")=="pliego" and x.get("profile",{}).get("test") and x.get("executable")]; assert len(paths)==1, paths; print(paths[0])')
install -m 755 "$target/release/pliego" "$work/$name/Pliego"
cp -R runtime "$work/$name/runtime"
install -m 644 docs/paquete-fedora.md "$work/$name/README.md"
cp assets/pliego.svg "$work/$name/"
install -m 755 "$test_binary" "$work/$name/pruebas-pliego"
(
  unset PLIEGO_PDFIUM PLIEGO_TESSERACT PLIEGO_TESSDATA LD_LIBRARY_PATH TESSDATA_PREFIX
  cd "$work"
  [[ $("$work/$name/Pliego" --version) == "Pliego $version" ]]
  "$work/$name/Pliego" --verificar-motores
  "$work/$name/pruebas-pliego" --include-ignored --test-threads=1
)
rm -- "$work/$name/pruebas-pliego"
tar -C "$work" -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
printf 'Paquete: %s/dist/%s.tar.gz\n' "$PWD" "$name"

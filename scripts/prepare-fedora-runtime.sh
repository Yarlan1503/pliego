#!/usr/bin/env bash
# Prepare a Linux/Fedora x86_64 runtime without writing to the system package DB.
set -euo pipefail
umask 022
cd -- "$(dirname -- "$0")/.."
[[ $(uname -s) = Linux && $(uname -m) = x86_64 ]] || exit 1
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
out="$work/runtime"
mkdir -p "$out/tessdata/configs" "$out/lib" "$out/licenses/pdfium" "$out/licenses/fedora" "$work/rpms" "$work/extracted"
fetch() { curl --fail --silent --show-error --location --retry 2 --max-time 120 "$1" --output "$2"; }
fetch 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8125/pdfium-linux-x64.tgz' "$work/pdfium.tgz"
printf 'e1c3ce6e270cb5e0c20816b379ad9f2c1309972697c505f508de92bf5e7d6659  %s\n' "$work/pdfium.tgz" | sha256sum -c
tar -xOzf "$work/pdfium.tgz" lib/libpdfium.so > "$out/libpdfium.so"
tar -xzf "$work/pdfium.tgz" -C "$out/licenses/pdfium" LICENSE licenses

dnf --setopt="cachedir=$work/cache" --setopt="logdir=$work/log" download --destdir="$work/rpms" \
  tesseract.x86_64 tesseract-libs.x86_64 leptonica.x86_64 tesseract-langpack-spa.noarch tesseract-langpack-eng.noarch
for package in "$work"/rpms/*.rpm; do
  rpmkeys --checksig "$package"
  (cd "$work/extracted" && rpm2cpio "$package" | cpio -idm --quiet)
done
base="$work/extracted/usr"
install -m755 "$base/bin/tesseract" "$out/"
cp -L "$base/lib64/libtesseract.so.5.5" "$base/lib64/libleptonica.so.6" "$out/lib/"
cp "$base/share/tesseract/tessdata/"{spa,eng}.traineddata "$out/tessdata/"
if [[ -e "$base/share/licenses" ]]; then cp -R "$base/share/licenses/." "$out/licenses/fedora/"; fi
repo=https://raw.githubusercontent.com/tesseract-ocr/tesseract/5.5.0
fetch "$repo/tessdata/pdf.ttf" "$out/tessdata/pdf.ttf"
for file in pdf txt hocr; do fetch "$repo/tessdata/configs/$file" "$out/tessdata/configs/$file"; done
fetch 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_best/4.1.0/LICENSE' "$out/licenses/tessdata-LICENSE"
LD_LIBRARY_PATH="$out/lib" "$out/tesseract" --tessdata-dir "$out/tessdata" --list-langs
mkdir -p runtime
cp -R "$out/." runtime/
printf 'Runtime Fedora: %s/runtime\n' "$PWD"

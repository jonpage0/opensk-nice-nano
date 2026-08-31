#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
wasefire="$repo/build/OpenSK/third_party/wasefire"
out="$repo/dist"
common_crypto=software-crypto-aes256-cbc,software-crypto-hmac-sha256,software-crypto-p256-ecdh,software-crypto-p256-ecdsa

if [[ ! -d "$wasefire" ]]; then
  echo "run ./setup.sh first" >&2
  exit 1
fi
mkdir -p "$out"

build() {
  local features="$1"
  (
    cd "$wasefire"
    cargo xtask --release --native \
      applet rust ../.. --opt-level=z --features=ctap1,config-command \
      runner nordic --board=supermini-direct --single-sided --opt-level=z \
      --features="$features" \
      --features="$common_crypto" \
      flash --artifacts
  )
}

build usb-ctap,approtect
cp "$wasefire/target/wasefire/opensk-supermini-direct.uf2" \
  "$out/opensk-supermini-nrf52840.uf2"

build usb-ctap,supermini-diagnostic
cp "$wasefire/target/wasefire/opensk-supermini-direct.uf2" \
  "$out/opensk-supermini-nrf52840-diagnostic.uf2"

(
  cd "$out"
  shasum -a 256 *.uf2 > SHA256SUMS
)
python3 "$repo/scripts/verify_uf2.py" "$out"/*.uf2
python3 "$repo/scripts/write_build_manifest.py"

printf 'built:\n'
cat "$out/SHA256SUMS"
printf 'manifest: %s\n' "$out/BUILD-MANIFEST.json"

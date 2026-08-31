#!/usr/bin/env bash
# Reproduce the build tree: pinned upstream + this repo's overlay.
set -euo pipefail

OPENSK_REV=b3b16fb3af12bd8249b9e2a6b4b5869d9036ccda
WASEFIRE_REV=6d8f4fc9714004af9d86b4218da0ce6d52db84f4

here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$here/build"
cd "$here/build"

if [ ! -d OpenSK ]; then
  git clone https://github.com/google/OpenSK.git
fi
cd OpenSK
git fetch --all --quiet
git checkout --quiet "$OPENSK_REV"
git submodule update --init --recursive --quiet

actual="$(git -C third_party/wasefire rev-parse HEAD)"
if [ "$actual" != "$WASEFIRE_REV" ]; then
  echo "warning: wasefire submodule at $actual, expected $WASEFIRE_REV" >&2
  git -C third_party/wasefire checkout --quiet "$WASEFIRE_REV"
fi

# Apply the overlay (full files, deterministic against the pins above).
rsync -a "$here/overlay/" ./

echo
echo "Build tree ready: $here/build/OpenSK"
echo "Next:"
echo "  cd build/OpenSK/third_party/wasefire"
echo "  cargo xtask --release --native \\"
echo "    applet rust ../.. --opt-level=z --features=ctap1,config-command \\"
echo "    runner nordic --board=supermini-direct --single-sided --opt-level=z \\"
echo "    --features=usb-ctap \\"
echo "    --features=software-crypto-aes256-cbc,software-crypto-hmac-sha256,software-crypto-p256-ecdh,software-crypto-p256-ecdsa \\"
echo "    flash --artifacts"
echo "UF2 lands at target/wasefire/opensk-supermini-direct.uf2"

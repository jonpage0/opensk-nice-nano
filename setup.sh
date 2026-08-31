#!/usr/bin/env bash
set -euo pipefail

OPENSK_REV=b3b16fb3af12bd8249b9e2a6b4b5869d9036ccda
WASEFIRE_REV=6d8f4fc9714004af9d86b4218da0ce6d52db84f4

repo="$(cd "$(dirname "$0")" && pwd)"
build="$repo/build/OpenSK"

if [[ ! -d "$build/.git" ]]; then
  mkdir -p "$repo/build"
  git clone https://github.com/google/OpenSK.git "$build"
fi

git -C "$build" fetch --quiet origin "$OPENSK_REV"
git -C "$build" checkout --quiet "$OPENSK_REV"
git -C "$build" reset --hard --quiet "$OPENSK_REV"
git -C "$build" submodule update --init --recursive --quiet
git -C "$build" submodule foreach --recursive \
  'git reset --hard --quiet && git clean -fd --quiet' >/dev/null

git -C "$build/third_party/wasefire" checkout --quiet "$WASEFIRE_REV"
rsync -a "$repo/overlay/" "$build/"

printf 'source tree ready: %s\n' "$build"
printf 'build firmware:     scripts/build_firmware.sh\n'

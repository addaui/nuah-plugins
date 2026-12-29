#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# As `nuah-wall/tests/run.sh`: built for Debian, then each test program in a throwaway container without network, side by side.
# Expects the clone of nuah beside the one of nuah-plugins until Nuah is released with `nuah-wall`.
set -eu
both=$(cd "$(dirname "$0")/../../../.." && pwd)
out="$both/nuah-plugins/target/wall-debian"; mkdir -p "$out"
docker run --rm --user "$(id -u):$(id -g)" -e CARGO_HOME=/out/cargo -e CARGO_TARGET_DIR=/out -v "$both:/src:ro" -v "$out:/out" \
  -w /src/nuah-plugins rust:1-slim-bookworm cargo test --locked -q -p nuah-wall-light --no-run --message-format=json-render-diagnostics > "$out/built.json"
pids=""; names=""
for t in $(grep '"test":true},"features"' "$out/built.json" | grep -o '"executable":"[^"]*"' | cut -d'"' -f4); do
  ( docker run --rm --init --network none --cap-drop ALL --cap-add SETUID --cap-add SETGID --cap-add CHOWN --cap-add KILL \
      --security-opt no-new-privileges --security-opt writable-cgroups=true --memory 3g --pids-limit 2000 -v "$out:/out:ro" \
      python:3.13-slim-bookworm "$t" --include-ignored "$@" > "$out/$(basename "$t").said" 2>&1 ) & pids="$pids $!"; names="$names $(basename "$t").said"
done
[ -n "$names" ] || { echo "no test was built"; exit 1; }
bad=0; for p in $pids; do wait "$p" || bad=1; done
cd "$out"; cat $names; exit $bad

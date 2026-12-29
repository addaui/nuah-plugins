#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# Built for Debian, then run in a throwaway container without network. Expects the clone of nuah beside the one of nuah-plugins.
set -eu
both=$(cd "$(dirname "$0")/../../../.." && pwd)
out="$both/nuah-plugins/target/wall-debian"; mkdir -p "$out"
docker build -q -t nuah-lambdas-test -f "$both/nuah-plugins/crates/nuah-package-store/tests/Dockerfile" "$(dirname "$0")" > /dev/null &
image=$!
docker run --rm --user "$(id -u):$(id -g)" -e CARGO_HOME=/out/cargo -e CARGO_TARGET_DIR=/out -v "$both:/src:ro" -v "$out:/out" \
  -w /src/nuah-plugins rust:1-slim-bookworm sh -c 'cargo build --locked --release -q -p nuah-wall-light && cargo test --locked -q -p nuah-lambdas --no-run --message-format=json-render-diagnostics' > "$out/lambdas.json"
wait $image
t=$(grep '"name":"lambdas"' "$out/lambdas.json" | grep -o '"executable":"[^"]*"' | cut -d'"' -f4)
[ -n "$t" ] || { echo "no test was built"; exit 1; }
# every test in a container of its own, side by side: they share nothing then
all=$(docker run --rm --network none -v "$out:/out:ro" nuah-lambdas-test "$t" --list | sed -n 's/: test$//p' | grep -- "${1:-}")
pids=""
for name in $all; do
  docker run --rm --init --network none --cap-drop ALL --cap-add SETUID --cap-add SETGID --cap-add CHOWN --cap-add KILL \
    --security-opt no-new-privileges --security-opt writable-cgroups=true --memory 2g --pids-limit 1000 -v "$out:/out:ro" -v "$both/nuah-plugins/crates/nuah-package-store/tests:/tests:ro" \
    -e REGISTRY=/tests/registry.py -e NUAH_HAND=/out/release/nuah-hand nuah-lambdas-test "$t" --include-ignored --exact "$name" --nocapture > "$out/lambdas-$name.said" 2>&1 & pids="$pids $!"
done
bad=0; for p in $pids; do wait "$p" || bad=1; done
for name in $all; do cat "$out/lambdas-$name.said"; done; exit $bad

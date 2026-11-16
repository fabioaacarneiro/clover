#!/usr/bin/env bash
# Verificação de cada passo (regra 12): formatação, clippy e testes.
# Uso: tools/check.sh            (tudo)
#      tools/check.sh -p CRATE   (só um crate)
set -euo pipefail
cd "$(dirname "$0")/.."
ARGS=("$@")
[ ${#ARGS[@]} -eq 0 ] && ARGS=(--workspace)

echo "==> cargo fmt --check"
cargo fmt --all -- --check
echo "==> cargo clippy"
cargo clippy "${ARGS[@]}" --all-targets -- -D warnings
echo "==> cargo test"
cargo test "${ARGS[@]}"
echo "==> OK"

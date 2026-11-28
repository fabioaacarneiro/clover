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
# Instalação numa pasta temporária (sem sudo, sem tocar no sistema).
if [ ${#@} -eq 0 ]; then
  echo "==> tools/test-install.sh"
  cargo build -q --workspace
  tools/test-install.sh
fi
# Testes de interface, sem tela (regra 17). Pule com CLOVER_SKIP_UI=1.
if [ -z "${CLOVER_SKIP_UI:-}" ] && [ ${#@} -eq 0 ]; then
  echo "==> tools/ui-test.py"
  tools/ui-test.py
fi
echo "==> OK"

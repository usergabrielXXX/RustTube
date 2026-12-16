#!/usr/bin/env bash
# Executa a validação completa: formato, clippy, testes e build.
# Uso: scripts/validar.sh [--fix] [--release]
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
  cat <<'EOF'
Uso: scripts/validar.sh [opções]

Opções:
  --fix       Formata o código com cargo fmt em vez de apenas verificar
  --release   Compila também em modo release
  -h, --help  Mostra esta ajuda
EOF
}

FIX=0
RELEASE=0
while [ $# -gt 0 ]; do
  case "$1" in
    --fix) FIX=1 ;;
    --release) RELEASE=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

for cmd in cargo; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Erro: comando obrigatório não encontrado: $cmd" >&2
    exit 1
  fi
done

etapa() {
  printf '\n\033[1m==> %s\033[0m\n' "$1"
}

etapa "Formato (cargo fmt)"
if [ "$FIX" -eq 1 ]; then
  cargo fmt --all
else
  cargo fmt --all -- --check
fi

etapa "Lint (cargo clippy)"
cargo clippy --all-targets -- -D warnings

etapa "Testes (cargo test)"
cargo test

if [ "$RELEASE" -eq 1 ]; then
  etapa "Build release (cargo build --release)"
  cargo build --release
else
  etapa "Build (cargo build)"
  cargo build
fi

printf '\n\033[32mValidação concluída com sucesso.\033[0m\n'

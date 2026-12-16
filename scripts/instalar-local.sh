#!/usr/bin/env bash
# Instala o RustTube para o usuário atual em ~/.local, sem sudo.
# Uso: scripts/instalar-local.sh [--no-build] [--uninstall]
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
  cat <<'EOF'
Uso: scripts/instalar-local.sh [opções]

Opções:
  --no-build   Não compila; usa target/release/rusttube existente
  --uninstall  Remove os arquivos instalados em ~/.local
  -h, --help   Mostra esta ajuda

Instala em:
  $PREFIX/bin/rusttube
  $PREFIX/share/applications/rusttube.desktop
  $PREFIX/share/icons/hicolor/{256x256,512x512}/apps/rusttube.png
  $PREFIX/share/doc/rusttube/{README.md,LICENSE}
PREFIX padrão: ~/.local (pode ser alterado por variável de ambiente).
EOF
}

NO_BUILD=0
UNINSTALL=0
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) NO_BUILD=1 ;;
    --uninstall) UNINSTALL=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

PREFIX="${PREFIX:-$HOME/.local}"
PREFIX="${PREFIX%/}"
BIN="$PREFIX/bin/rusttube"
DESKTOP="$PREFIX/share/applications/rusttube.desktop"
ICONE256="$PREFIX/share/icons/hicolor/256x256/apps/rusttube.png"
ICONE512="$PREFIX/share/icons/hicolor/512x512/apps/rusttube.png"
DOCDIR="$PREFIX/share/doc/rusttube"

atualizar_caches() {
  if command -v update-desktop-database >/dev/null 2>&1 && [ -d "$PREFIX/share/applications" ]; then
    update-desktop-database -q "$PREFIX/share/applications" 2>/dev/null || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1 && [ -d "$PREFIX/share/icons/hicolor" ]; then
    gtk-update-icon-cache -q -t -f "$PREFIX/share/icons/hicolor" 2>/dev/null || true
  fi
}

if [ "$UNINSTALL" -eq 1 ]; then
  removidos=0
  for arq in "$BIN" "$DESKTOP" "$ICONE256" "$ICONE512" "$DOCDIR/README.md" "$DOCDIR/LICENSE"; do
    if [ -e "$arq" ]; then
      rm -f "$arq"
      removidos=$((removidos+1))
    fi
  done
  rmdir "$DOCDIR" 2>/dev/null || true
  atualizar_caches
  echo "Removidos $removidos arquivo(s) de $PREFIX."
  exit 0
fi

BIN_SRC="target/release/rusttube"
if [ "$NO_BUILD" -eq 0 ]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Erro: cargo não encontrado para compilar." >&2
    exit 1
  fi
  echo "Compilando release..."
  cargo build --release
fi

if [ ! -x "$BIN_SRC" ]; then
  echo "Erro: binário não encontrado: $BIN_SRC" >&2
  echo "Rode: cargo build --release" >&2
  exit 1
fi

for arq in README.md LICENSE assets/rusttube-256.png assets/rusttube-512.png; do
  if [ ! -f "$arq" ]; then
    echo "Erro: arquivo obrigatório ausente: $arq" >&2
    exit 1
  fi
done

for cmd in install; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Erro: comando obrigatório não encontrado: $cmd" >&2
    exit 1
  fi
done

mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" \
         "$PREFIX/share/icons/hicolor/256x256/apps" \
         "$PREFIX/share/icons/hicolor/512x512/apps" \
         "$DOCDIR"

install -m 755 "$BIN_SRC" "$BIN"
install -m 644 README.md LICENSE "$DOCDIR/"
install -m 644 assets/rusttube-256.png "$ICONE256"
install -m 644 assets/rusttube-512.png "$ICONE512"

cat > "$DESKTOP" <<DESK
[Desktop Entry]
Type=Application
Name=RustTube
Comment=Player de YouTube leve
Exec=rusttube interface
Icon=rusttube
Terminal=false
Categories=AudioVideo;Video;Player;
Keywords=YouTube;video;player;multimidia;
StartupNotify=true
DESK
chmod 644 "$DESKTOP"

atualizar_caches

echo "Instalado em $PREFIX:"
ls -lh "$BIN"
echo
echo "Certifique-se de que $PREFIX/bin está no PATH."
echo "Para desinstalar: ./scripts/instalar-local.sh --uninstall"

#!/usr/bin/env bash
# Gera o pacote .deb do RustTube em dist/.
# Uso: scripts/empacotar.sh [--no-build]
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
  cat <<'EOF'
Uso: scripts/empacotar.sh [opções]

Opções:
  --no-build   Não compila; usa target/release/rusttube existente
  -h, --help   Mostra esta ajuda
EOF
}

NO_BUILD=0
while [ $# -gt 0 ]; do
  case "$1" in
    --no-build) NO_BUILD=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

for cmd in dpkg-deb dpkg install; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "Erro: comando obrigatório não encontrado: $cmd" >&2
    echo "Este script precisa de ferramentas Debian (dpkg-deb/dpkg)." >&2
    exit 1
  fi
done

if [ ! -f Cargo.toml ]; then
  echo "Erro: Cargo.toml não encontrado (rode a partir do projeto)." >&2
  exit 1
fi

VER=""
if command -v cargo >/dev/null 2>&1; then
  if command -v python3 >/dev/null 2>&1; then
    VER=$(cargo metadata --no-deps --format-version 1 2>/dev/null \
      | python3 -c "import json,sys; print(json.load(sys.stdin)['packages'][0]['version'])" 2>/dev/null \
      || true)
  fi
fi
if [ -z "$VER" ]; then
  VER=$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)
fi
if [ -z "$VER" ]; then
  echo "Erro: não foi possível determinar a versão." >&2
  exit 1
fi
if ! printf '%s' "$VER" | grep -Eq '^[0-9][A-Za-z0-9.+:~-]*$'; then
  echo "Erro: versão inválida para pacote Debian: $VER" >&2
  exit 1
fi

ARCH=$(dpkg --print-architecture)
case "$ARCH" in
  amd64|arm64|armhf|i386|ppc64el|riscv64|s390x) ;;
  *)
    echo "Aviso: arquitetura Debian pouco comum: $ARCH" >&2
    ;;
esac
BIN="target/release/rusttube"

if [ "$NO_BUILD" -eq 0 ]; then
  if ! command -v cargo >/dev/null 2>&1; then
    echo "Erro: cargo não encontrado para compilar." >&2
    exit 1
  fi
  echo "Compilando release..."
  cargo build --release
fi

if [ ! -x "$BIN" ]; then
  echo "Erro: binário não encontrado: $BIN" >&2
  echo "Rode: cargo build --release" >&2
  exit 1
fi

for arq in README.md LICENSE assets/rusttube-256.png assets/rusttube-512.png; do
  if [ ! -f "$arq" ]; then
    echo "Erro: arquivo obrigatório ausente: $arq" >&2
    exit 1
  fi
done

PKGDIR=$(mktemp -d "/tmp/rusttube_${VER}_${ARCH}.XXXXXX")
chmod 755 "$PKGDIR"
trap 'rm -rf "$PKGDIR"' EXIT

mkdir -p "$PKGDIR/DEBIAN" "$PKGDIR/usr/bin" \
         "$PKGDIR/usr/share/applications" "$PKGDIR/usr/share/doc/rusttube" \
         "$PKGDIR/usr/share/icons/hicolor/256x256/apps" \
         "$PKGDIR/usr/share/icons/hicolor/512x512/apps" \
         "$PKGDIR/usr/share/pixmaps"

install -m 755 "$BIN" "$PKGDIR/usr/bin/rusttube"
install -m 644 README.md LICENSE "$PKGDIR/usr/share/doc/rusttube/"
install -m 644 LICENSE "$PKGDIR/usr/share/doc/rusttube/copyright"
install -m 644 assets/rusttube-256.png "$PKGDIR/usr/share/icons/hicolor/256x256/apps/rusttube.png"
install -m 644 assets/rusttube-512.png "$PKGDIR/usr/share/icons/hicolor/512x512/apps/rusttube.png"
install -m 644 assets/rusttube-256.png "$PKGDIR/usr/share/pixmaps/rusttube.png"

cat > "$PKGDIR/usr/share/applications/rusttube.desktop" <<DESK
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
chmod 644 "$PKGDIR/usr/share/applications/rusttube.desktop"

# Atualiza caches do desktop e de ícones ao instalar/remover, quando as
# ferramentas existirem no sistema.
cat > "$PKGDIR/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
POSTINST
cat > "$PKGDIR/DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
POSTRM
chmod 755 "$PKGDIR/DEBIAN/postinst" "$PKGDIR/DEBIAN/postrm"

INSTALLED_SIZE=$(du -sk "$PKGDIR/usr" | cut -f1)
MAINTAINER="${MAINTAINER:-Gabriel <gabriel@local>}"
HOMEPAGE="${HOMEPAGE:-https://github.com/usergabrielXXX/RustTube}"

cat > "$PKGDIR/DEBIAN/control" <<CTRL
Package: rusttube
Version: ${VER}
Section: video
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Depends: libqt6core6, libqt6gui6, libqt6qml6, libqt6quick6, qml6-module-qtquick-controls, mpv, curl
Recommends: yt-dlp, ffmpeg
Maintainer: ${MAINTAINER}
Homepage: ${HOMEPAGE}
Description: Player de YouTube leve para Linux
 Cliente leve de YouTube em Rust com Qt6/QML, mpv e yt-dlp.
CTRL

mkdir -p dist
ARQ="dist/rusttube_${VER}_${ARCH}.deb"
dpkg-deb --build --root-owner-group "$PKGDIR" "$ARQ"

echo
ls -lh "$ARQ"
if command -v sha256sum >/dev/null 2>&1; then
  BASE=$(basename "$ARQ")
  HASH=$(sha256sum "$ARQ" | cut -d' ' -f1)
  printf '%s  %s\n' "$HASH" "$BASE" | tee "$ARQ.sha256"
  SUMFILE="dist/SHA256SUMS"
  if [ -f "$SUMFILE" ]; then
    grep -v "  $BASE\$" "$SUMFILE" > "$SUMFILE.tmp" || true
  else
    : > "$SUMFILE.tmp"
  fi
  printf '%s  %s\n' "$HASH" "$BASE" >> "$SUMFILE.tmp"
  sort "$SUMFILE.tmp" > "$SUMFILE"
  rm -f "$SUMFILE.tmp"
  echo "Checksums: $ARQ.sha256 e $SUMFILE"
fi

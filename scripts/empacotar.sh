#!/usr/bin/env bash
# Gera o pacote .deb do RustTube em dist/.
# Uso: scripts/empacotar.sh
set -euo pipefail
cd "$(dirname "$0")/.."

VER=$(grep '^version' Cargo.toml | head -1 | cut -d'"' -f2)
ARCH=$(dpkg --print-architecture)
PKGDIR=$(mktemp -d "/tmp/rusttube_${VER}_${ARCH}.XXXXXX")
trap 'rm -rf "$PKGDIR"' EXIT

mkdir -p "$PKGDIR/DEBIAN" "$PKGDIR/usr/bin" \
         "$PKGDIR/usr/share/applications" "$PKGDIR/usr/share/doc/rusttube" \
         "$PKGDIR/usr/share/icons/hicolor/256x256/apps" \
         "$PKGDIR/usr/share/icons/hicolor/512x512/apps" \
         "$PKGDIR/usr/share/pixmaps"

install -m 755 target/release/rusttube "$PKGDIR/usr/bin/rusttube"
install -m 644 README.md LICENSE "$PKGDIR/usr/share/doc/rusttube/"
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
StartupNotify=true
DESK

cat > "$PKGDIR/DEBIAN/control" <<CTRL
Package: rusttube
Version: ${VER}
Section: video
Priority: optional
Architecture: ${ARCH}
Depends: libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4), mpv, curl
Recommends: yt-dlp
Maintainer: Gabriel <gabriel@local>
Description: Player de YouTube leve para Linux
 Cliente leve de YouTube em Rust com GTK4/libadwaita, mpv e yt-dlp.
CTRL

mkdir -p dist
ARQ="dist/rusttube_${VER}_${ARCH}.deb"
dpkg-deb --build "$PKGDIR" "$ARQ"
( cd dist && sha256sum "$(basename "$ARQ")" > "rusttube_${VER}_${ARCH}.deb.sha256" )

# Assinatura opcional (detached). Defina RUSTTUBE_GPG_KEY com o ID/fingerprint.
if [ -n "${RUSTTUBE_GPG_KEY:-}" ]; then
  gpg --batch --yes --armor --local-user "$RUSTTUBE_GPG_KEY" --detach-sign --output "${ARQ}.asc" "$ARQ"
  echo "assinatura: ${ARQ}.asc"
fi

ls -lh "$ARQ" "dist/rusttube_${VER}_${ARCH}.deb.sha256" "${ARQ}.asc" 2>/dev/null || true

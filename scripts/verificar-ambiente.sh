#!/usr/bin/env bash
# Verifica se o sistema tem o necessário para compilar e rodar o RustTube.
# Uso: ./scripts/verificar-ambiente.sh

set -u

ok=0
warn=0
fail=0

verde() { printf '\033[32m%s\033[0m' "$1"; }
amarelo() { printf '\033[33m%s\033[0m' "$1"; }
vermelho() { printf '\033[31m%s\033[0m' "$1"; }
negrito() { printf '\033[1m%s\033[0m' "$1"; }

tem() { command -v "$1" >/dev/null 2>&1; }

versao() {
  local cmd="$1"; shift
  "$cmd" "$@" 2>/dev/null | head -n 1 | tr -d '\r'
}

marcar_ok() {
  ok=$((ok+1))
  printf "  [$(verde OK)] %s\n" "$1"
}
marcar_warn() {
  warn=$((warn+1))
  printf "  [$(amarelo AVISO)] %s\n" "$1"
}
marcar_fail() {
  fail=$((fail+1))
  printf "  [$(vermelho FALTA)] %s\n" "$1"
}

dica_pacotes() {
  if tem apt-get; then
    echo "    Dica (Debian/Ubuntu): $1"
  elif tem dnf; then
    echo "    Dica (Fedora): $2"
  elif tem pacman; then
    echo "    Dica (Arch): $3"
  elif tem zypper; then
    echo "    Dica (openSUSE): $4"
  elif tem apk; then
    echo "    Dica (Alpine): $5"
  else
    echo "    Dica: instale o pacote equivalente na sua distro."
  fi
}

pkg_existe() {
  tem pkg-config && pkg-config --exists "$1" 2>/dev/null
}

pkg_versao() {
  pkg-config --modversion "$1" 2>/dev/null
}

echo
negrito "RustTube — verificação de ambiente"; echo
echo "Sistema: $(uname -srm 2>/dev/null || echo '?')"
if [ -f /etc/os-release ]; then
  # shellcheck disable=SC1091
  . /etc/os-release
  echo "Distro:  ${PRETTY_NAME:-${NAME:-?}}"
fi
echo

negrito "Compilação (obrigatório)"; echo

if tem cargo; then
  marcar_ok "cargo: $(versao cargo --version)"
else
  marcar_fail "cargo (Rust toolchain)"
  echo "    Instale Rust: https://rustup.rs"
fi

if tem rustc; then
  marcar_ok "rustc: $(versao rustc --version)"
else
  marcar_fail "rustc (Rust toolchain)"
  echo "    Instale Rust: https://rustup.rs"
fi

if tem pkg-config; then
  marcar_ok "pkg-config: $(versao pkg-config --version)"
else
  marcar_fail "pkg-config"
  dica_pacotes \
    "sudo apt install pkg-config" \
    "sudo dnf install pkgconf-pkg-config" \
    "sudo pacman -S pkgconf" \
    "sudo zypper install pkg-config" \
    "sudo apk add pkgconf"
fi

if tem cc || tem gcc || tem clang; then
  if tem cc; then
    marcar_ok "compilador C/linker: $(versao cc --version)"
  elif tem gcc; then
    marcar_ok "compilador C/linker: $(versao gcc --version)"
  else
    marcar_ok "compilador C/linker: $(versao clang --version)"
  fi
else
  marcar_fail "compilador C/linker (cc/gcc/clang)"
  dica_pacotes \
    "sudo apt install build-essential" \
    "sudo dnf install gcc" \
    "sudo pacman -S base-devel" \
    "sudo zypper install gcc" \
    "sudo apk add build-base"
fi

if pkg_existe gtk4; then
  marcar_ok "GTK4 (dev): $(pkg_versao gtk4)"
else
  marcar_fail "GTK4 desenvolvimento (gtk4 >= 4.10)"
  dica_pacotes \
    "sudo apt install libgtk-4-dev" \
    "sudo dnf install gtk4-devel" \
    "sudo pacman -S gtk4" \
    "sudo zypper install gtk4-devel" \
    "sudo apk add gtk4.0-dev"
fi

if pkg_existe libadwaita-1; then
  marcar_ok "libadwaita (dev): $(pkg_versao libadwaita-1)"
else
  marcar_fail "libadwaita desenvolvimento (>= 1.4)"
  dica_pacotes \
    "sudo apt install libadwaita-1-dev" \
    "sudo dnf install libadwaita-devel" \
    "sudo pacman -S libadwaita" \
    "sudo zypper install libadwaita-devel" \
    "sudo apk add libadwaita-dev"
fi

echo
negrito "Execução (obrigatório/recomendado)"; echo

if tem mpv; then
  marcar_ok "mpv: $(versao mpv --version)"
else
  marcar_fail "mpv (player)"
  dica_pacotes \
    "sudo apt install mpv" \
    "sudo dnf install mpv" \
    "sudo pacman -S mpv" \
    "sudo zypper install mpv" \
    "sudo apk add mpv"
fi

if tem curl; then
  marcar_ok "curl: $(versao curl --version)"
else
  marcar_fail "curl (API/download de miniaturas)"
  dica_pacotes \
    "sudo apt install curl" \
    "sudo dnf install curl" \
    "sudo pacman -S curl" \
    "sudo zypper install curl" \
    "sudo apk add curl"
fi

if tem yt-dlp; then
  marcar_ok "yt-dlp: $(versao yt-dlp --version)"
else
  marcar_warn "yt-dlp (fallback de busca/extração) — recomendado"
  echo "    Instale a versão mais recente: https://github.com/yt-dlp/yt-dlp"
fi

if tem ffmpeg; then
  marcar_ok "ffmpeg: $(versao ffmpeg -version)"
else
  marcar_warn "ffmpeg (útil para yt-dlp/formatos) — recomendado"
  dica_pacotes \
    "sudo apt install ffmpeg" \
    "sudo dnf install ffmpeg" \
    "sudo pacman -S ffmpeg" \
    "sudo zypper install ffmpeg" \
    "sudo apk add ffmpeg"
fi

if tem xdg-open; then
  marcar_ok "xdg-open: disponível"
else
  marcar_warn "xdg-open (abrir links/pastas) — opcional"
fi

echo
negrito "Resumo"; echo
echo "  OK:      $ok"
echo "  Avisos:  $warn"
echo "  Faltas:  $fail"
echo

if [ "$fail" -eq 0 ]; then
  verde "Ambiente pronto para compilar/rodar o RustTube."; echo
  echo "Próximo passo:"
  echo "  cargo run -- interface"
  exit 0
else
  vermelho "Faltam dependências obrigatórias."; echo
  echo "Instale os itens marcados como FALTA e rode este script novamente."
  exit 1
fi

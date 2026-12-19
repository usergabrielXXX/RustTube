#!/usr/bin/env bash
# Verifica se o sistema tem o necessário para compilar e rodar o RustTube.
# Uso: ./scripts/verificar-ambiente.sh [opções]

set -u

usage() {
  cat <<'EOF'
Uso: scripts/verificar-ambiente.sh [opções]

Opções:
  --no-color   Desliga as cores (também respeita NO_COLOR e saída não interativa)
  -h, --help   Mostra esta ajuda
EOF
}

USAR_COR=1
if [ ! -t 1 ] || [ -n "${NO_COLOR:-}" ]; then
  USAR_COR=0
fi

while [ $# -gt 0 ]; do
  case "$1" in
    --no-color) USAR_COR=0 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Opção desconhecida: $1" >&2; usage >&2; exit 2 ;;
  esac
  shift
done

ok=0
warn=0
fail=0

if [ "$USAR_COR" -eq 1 ]; then
  cor_verde=$'\033[32m'
  cor_amarelo=$'\033[33m'
  cor_vermelho=$'\033[31m'
  cor_negrito=$'\033[1m'
  cor_reset=$'\033[0m'
else
  cor_verde=""
  cor_amarelo=""
  cor_vermelho=""
  cor_negrito=""
  cor_reset=""
fi

verde() { printf '%s%s%s' "$cor_verde" "$1" "$cor_reset"; }
amarelo() { printf '%s%s%s' "$cor_amarelo" "$1" "$cor_reset"; }
vermelho() { printf '%s%s%s' "$cor_vermelho" "$1" "$cor_reset"; }
negrito() { printf '%s%s%s' "$cor_negrito" "$1" "$cor_reset"; }

tem() { command -v "$1" >/dev/null 2>&1; }

versao() {
  local cmd="$1"; shift
  "$cmd" "$@" 2>/dev/null | head -n 1 | tr -d '\r'
}

marcar_ok() {
  ok=$((ok+1))
  printf "  [%s] %s\n" "$(verde OK)" "$1"
}
marcar_warn() {
  warn=$((warn+1))
  printf "  [%s] %s\n" "$(amarelo AVISO)" "$1"
}
marcar_fail() {
  fail=$((fail+1))
  printf "  [%s] %s\n" "$(vermelho FALTA)" "$1"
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

pkg_ao_menos() {
  tem pkg-config && pkg-config --atleast-version="$2" "$1" 2>/dev/null
}

# Confere se a versão de um programa é >= major.minor.
versao_ao_menos() {
  local v="$1" alvo_major="$2" alvo_minor="$3"
  local major="${v%%.*}"
  local resto="${v#*.}"
  local minor="${resto%%[.-]*}"
  case "$major" in ''|*[!0-9]*) return 1 ;; esac
  case "$minor" in ''|*[!0-9]*) return 1 ;; esac
  [ "$major" -gt "$alvo_major" ] && return 0
  [ "$major" -eq "$alvo_major" ] && [ "$minor" -ge "$alvo_minor" ]
}

echo
negrito "RustTube — verificação de ambiente"; echo
echo "Sistema: $(uname -srm 2>/dev/null || echo '?')"
if [ -f /etc/os-release ]; then
  # shellcheck disable=SC1091
  . /etc/os-release
  echo "Distro:  ${PRETTY_NAME:-${NAME:-?}}"
fi
SESSAO="${XDG_SESSION_TYPE:-desconhecida}"
echo "Sessão gráfica: ${SESSAO} (DISPLAY=${DISPLAY:-não} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-não})"
echo

negrito "Compilação (obrigatório)"; echo

if tem cargo; then
  cargo_versao=$(versao cargo --version)
  cargo_num=$(printf '%s' "$cargo_versao" | awk '{print $2}')
  if versao_ao_menos "$cargo_num" 1 78; then
    marcar_ok "cargo: $cargo_versao"
  else
    marcar_fail "cargo $cargo_num é antigo (o Cargo.lock v4 pede >= 1.78)"
    echo "    Atualize Rust: rustup update stable"
  fi
else
  marcar_fail "cargo (Rust toolchain)"
  echo "    Instale Rust: https://rustup.rs"
fi

if tem rustc; then
  rustc_versao=$(versao rustc --version)
  rustc_num=$(printf '%s' "$rustc_versao" | awk '{print $2}')
  if versao_ao_menos "$rustc_num" 1 78; then
    marcar_ok "rustc: $rustc_versao"
  else
    marcar_fail "rustc $rustc_num é antigo (recomendado >= 1.78)"
    echo "    Atualize Rust: rustup update stable"
  fi
else
  marcar_fail "rustc (Rust toolchain)"
  echo "    Instale Rust: https://rustup.rs"
fi

if tem git; then
  marcar_ok "git: $(versao git --version)"
else
  marcar_warn "git (clonar/atualizar código) — recomendado"
  dica_pacotes \
    "sudo apt install git" \
    "sudo dnf install git" \
    "sudo pacman -S git" \
    "sudo zypper install git" \
    "sudo apk add git"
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

if pkg_existe Qt6Core; then
  marcar_ok "Qt6Core (dev): $(pkg_versao Qt6Core)"
else
  marcar_fail "Qt6 desenvolvimento (Qt6Core >= 6.4)"
  dica_pacotes \
    "sudo apt install qt6-base-dev qt6-declarative-dev" \
    "sudo dnf install qt6-qtbase-devel qt6-qtdeclarative-devel" \
    "sudo pacman -S qt6-base qt6-declarative" \
    "sudo zypper install qt6-base-devel qt6-declarative-devel" \
    "sudo apk add qt6-qtbase-dev qt6-qtdeclarative-dev"
fi

if pkg_existe Qt6Quick; then
  marcar_ok "Qt6Quick (dev): $(pkg_versao Qt6Quick)"
else
  marcar_fail "Qt6Quick desenvolvimento (Qt6Quick)"
  dica_pacotes \
    "sudo apt install qt6-declarative-dev qml6-module-qtquick-controls" \
    "sudo dnf install qt6-qtdeclarative-devel" \
    "sudo pacman -S qt6-declarative" \
    "sudo zypper install qt6-declarative-devel" \
    "sudo apk add qt6-qtdeclarative-dev"
fi

if pkg_existe Qt6Gui; then
  marcar_ok "Qt6Gui (dev): $(pkg_versao Qt6Gui)"
else
  marcar_fail "Qt6Gui desenvolvimento (Qt6Gui)"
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
  marcar_ok "yt-dlp: $(versao yt-dlp --version) ($(command -v yt-dlp))"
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
negrito "Configuração do RustTube"; echo

if [ -n "${RUSTTUBE_YOUTUBE_API_KEY:-}" ]; then
  marcar_ok "API do YouTube: chave definida por variável de ambiente (oculta)"
else
  CFG="${XDG_CONFIG_HOME:-$HOME/.config}/rusttube/config.json"
  if [ -f "$CFG" ]; then
    if grep -Eq '"youtube_api_key"[[:space:]]*:[[:space:]]*"[^"[:space:]]+' "$CFG" 2>/dev/null; then
      marcar_ok "API do YouTube: chave encontrada em $CFG (oculta)"
    else
      marcar_warn "config.json existe, mas sem youtube_api_key válida (busca usará yt-dlp)"
    fi
    if tem stat; then
      perm=$(stat -c '%a' "$CFG" 2>/dev/null || echo "?")
      if [ "$perm" != "600" ]; then
        marcar_warn "permissão de $CFG é $perm (recomendado 600: chmod 600 \"$CFG\")"
      fi
    fi
  else
    marcar_warn "API do YouTube não configurada (busca usará yt-dlp)"
    echo "    Opcional: crie $CFG com sua chave (veja o README)."
  fi
fi

echo
negrito "Extras (opcionais)"; echo

if tem deno; then
  marcar_ok "deno (runtime JS do yt-dlp): $(versao deno --version)"
elif tem node; then
  marcar_ok "node (runtime JS do yt-dlp): $(versao node --version)"
elif tem qjs; then
  marcar_ok "qjs (runtime JS do yt-dlp): disponível"
else
  marcar_warn "runtime JS para yt-dlp (deno/node/qjs) — recomendado"
  echo "    O yt-dlp pode precisar de um runtime JS para alguns vídeos."
fi

if tem rustfmt || cargo fmt --version >/dev/null 2>&1; then
  marcar_ok "rustfmt: disponível"
else
  marcar_warn "rustfmt (contribuição) — opcional"
fi

if cargo clippy --version >/dev/null 2>&1; then
  marcar_ok "clippy: disponível"
else
  marcar_warn "clippy (contribuição) — opcional"
fi

if [ "$SESSAO" = "wayland" ]; then
  if dpkg -s qt6-wayland >/dev/null 2>&1 || compgen -G "/usr/lib/*/qt6/plugins/platforms/libqwayland-*.so" >/dev/null; then
    marcar_ok "Sessão Wayland: Qt Wayland disponível (embed de vídeo usa janela externa do mpv; XWayland usa o embed X11)"
  else
    marcar_warn "Sessão Wayland: instale qt6-wayland para a UI nativa (ou use QT_QPA_PLATFORM=xcb via XWayland)"
  fi
elif [ "$SESSAO" = "x11" ]; then
  marcar_ok "Sessão X11: compatível com embed do mpv"
else
  marcar_warn "Sessão gráfica não identificada; o embed do mpv depende de X11/XWayland"
fi

if tem dpkg-deb; then
  marcar_ok "dpkg-deb: disponível (empacotamento .deb)"
else
  marcar_warn "dpkg-deb (empacotamento .deb) — opcional"
fi

echo
negrito "Resumo"; echo
echo "  OK:      $ok"
echo "  Avisos:  $warn"
echo "  Faltas:  $fail"
echo

if [ "$fail" -eq 0 ]; then
  verde "Ambiente pronto para compilar/rodar o RustTube."; echo
  echo "Próximos passos:"
  echo "  ./scripts/validar.sh --release    # fmt, clippy, testes e build"
  echo "  ./scripts/instalar-local.sh       # instala em ~/.local (sem sudo)"
  echo "  cargo run -- interface"
  exit 0
else
  vermelho "Faltam dependências obrigatórias."; echo
  echo "Instale os itens marcados como FALTA e rode este script novamente."
  exit 1
fi

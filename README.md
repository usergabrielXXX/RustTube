# RustTube

> **Aviso:** projeto em fase inicial. Ainda há bugs e muitas coisas para fazer/melhorar.

Player de YouTube leve para **Linux**, escrito em **Rust** com **Qt6 + QML** (via `qmetaobject`). Tendências, busca e metadados vêm da **YouTube Data API
v3**; quando a API falha ou a cota acaba, a busca cai automaticamente para o
**yt-dlp**. A reprodução usa o **mpv** por streaming (VA-API), embutido na
janela em X11. Sem WebEngine, sem Electron; sem login Google.

> **Status:** aplicativo funcional — interface gráfica com tendências, busca,
> modo “assistindo” (vídeo + coluna lateral), tela cheia, histórico,
> inscrições por RSS, SponsorBlock, legendas/CC, download sob demanda e
> atualização manual pelo código-fonte.

## Destaques

- **Leve:** sem navegador embutido; o app controla o `mpv` por IPC.
- **Player embutido:** vídeo dentro da janela (X11 `--wid`, inclusive via XWayland),
  com fallback para janela externa do `mpv` quando o embed não está disponível
  (no Wayland nativo, o vídeo abre em janela separada). O comando `diagnostico`
  mostra o backend gráfico em uso e o modo de embed.
- **API oficial + fallback:** YouTube Data API v3 para tendências/busca;
  fallback automático para `yt-dlp` na busca.
- **Filtros em um painel único:** o botão **Filtros** na barra abre um painel
  com todas as opções de tendências e busca (categoria, ordem, duração, ao vivo,
  tipo, definição, legenda, incorporável e período). Um distintivo com o número
  de filtros ativos aparece no botão quando algo sai do padrão.
- **Filtros de busca:** tipo (vídeos/canais/playlists), ordem, duração,
  categoria, HD, legenda, incorporável e período (última hora a 30 dias);
  cartões mostram selos HD/CC, espectadores ao vivo e contagem de comentários.
- **Comentários:** ordenação por relevância/mais recentes e carregamento de
  respostas.
- **Canais:** página do canal com avatar, inscritos, descrição, uploads
  paginados, vídeos populares, playlists, seções e inscrição RSS; busca por
  `@handle` e URLs de canal.
- **Modo assistindo:** vídeo à esquerda e recomendações/resultados à direita;
  pesquisar durante a reprodução mantém o vídeo tocando.
- **Tela cheia:** F11 ou botão da barra; `Esc` sai da tela cheia.
- **Controles próprios:** barra com pausa, seek, volume, autoplay, SponsorBlock
  e tela cheia (sem OSC do mpv).
- **SponsorBlock:** pula trechos de patrocinador/autopromoção/interação via API
  do SponsorBlock (pode ser desligado).
- **Biblioteca local:** histórico, fila manual (“Assistir depois”) e inscrições
  por RSS (sem login), salvos em `~/.config/rusttube/` (`historico.json`,
  `fila.json`, `inscricoes.json`).
- **Retomar de onde parou:** a posição de reprodução é salva por vídeo no
  histórico (`historico.json`); cartões com progresso mostram “Continuar de
  mm:ss” e, ao reabrir, o app oferece continuar ou começar do início. A posição
  é limpa ao terminar o vídeo, ao escolher “Começar do início” no menu do
  player ou ao começar um vídeo do zero.
- **Fila manual (Assistir depois):** enfileire vídeos pelos cartões/menu, veja a
  fila na seção dedicada e reordene/remova/limpe itens; o próximo da fila
  manual tem prioridade na reprodução.
- **Vídeos recentes das inscrições:** reúne os feeds RSS de todos os canais
  inscritos, ordena por data (até 100 vídeos) e mantém cache curto de 5 minutos
  em `~/.cache/rusttube/inscricoes-videos.json`, baixando os feeds em paralelo.
- **Sugestões de busca:** dropdown posicionado abaixo do campo (sem cobrir o
  texto digitado), com histórico local e sugestões do YouTube agrupados em
  “Buscas recentes” e “Sugestões”. Ícones em destaque, termo digitado realçado,
  rodapé com atalhos (`↑ ↓`, `Enter`, `Esc`), navegação por teclado e debounce
  de 200 ms.
- **Interface polida:** grade responsiva (1–5 colunas) com miniaturas 16:9,
  toasts para ações rápidas, e diálogo de “Atalhos”
  teclado” e “Sobre o RustTube”.
- **Rolagem fluida:** paginação disparada uma vez por aproximação ao fim da
  lista (sem flood de mensagens no main loop), miniaturas aplicadas em pequenos
  lotes por frame, altura dos cartões recalculada só quando a largura muda e
  guard de paginação atrelado à geração da consulta (não trava ao trocar busca
  ou filtro).
- **Legendas/CC:** ligar/desligar no menu do player e escolher idioma/faixa
  (manual ou automática) entre as disponíveis no vídeo; o `yt-dlp` baixa para
  `~/.cache/rusttube/legendas/` e o `mpv` exibe via `sub-add`. A preferência é
  salva e, sem escolha manual, prefere português, depois inglês, depois a
  primeira faixa disponível.
- **Opções do player (engrenagem):** qualidade (automática/720p/480p/360p/
  1080p/1440p/2160p/melhor), velocidade (0,25x–2x), repetir vídeo, SponsorBlock,
  legendas/CC, abrir canal, próximo da fila, começar do início, log do mpv e
  parar a reprodução.
- **Capítulos:** timestamps da descrição viram botões de seek no painel do vídeo.
- **Região/idioma:** menu “Região e idioma…” usa `i18nRegions`/`i18nLanguages`.
- **Erros acionáveis:** falhas do yt-dlp/mpv mostram dica (anti-bot, 403,
  vídeo privado, rede, extração) e o log fica em `~/.cache/rusttube/mpv.log`.
  Em falhas transitórias de início (403/sem dados), o player tenta reabrir
  automaticamente uma vez.
- **Download opcional:** pela interface, diálogo com tipo (Vídeo/Áudio mp3),
  qualidade (Melhor/1080p/720p/480p/360p), pasta de destino, progresso em tempo
  real do `yt-dlp`, cancelamento e atalho para abrir a pasta; preferências
  salvas em `preferencias.json`. Também disponível via
  `cargo run -- baixar "<url>"` (pasta padrão `~/Vídeos/RustTube/`).


## Tutorial rápido (compilar e rodar)

### 1) Instalar dependências do sistema

No Debian/Ubuntu/Linux Mint:

```sh
sudo apt update
sudo apt install -y git curl build-essential pkg-config qt6-base-dev qt6-declarative-dev qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-window qml6-module-qtqml-workerscript qt6-wayland libgl1-mesa-dev libx11-dev mpv yt-dlp
```

> `qt6-wayland` é necessário para a interface nativa em sessões Wayland; em
> X11 (ou com `QT_QPA_PLATFORM=xcb` via XWayland) os plugins `xcb`/X11 bastam.

> Dica: prefira um `yt-dlp` recente (binário oficial ou `pipx`), pois a versão
> do repositório pode ficar desatualizada.

### 2) Instalar o Rust (se ainda não tiver)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

### 3) Baixar o projeto

```sh
git clone https://github.com/usergabrielXXX/RustTube.git
cd RustTube
```

### 4) Configurar a chave da YouTube Data API v3

Crie uma chave no Google Cloud, ative a **YouTube Data API v3** e restrinja a
chave a essa API. Depois salve localmente (fora do Git):

```sh
mkdir -p ~/.config/rusttube
cat > ~/.config/rusttube/config.json <<'JSON'
{
  "youtube_api_key": "SUA_CHAVE_AQUI"
}
JSON
chmod 600 ~/.config/rusttube/config.json
```

Também funciona com variável de ambiente (tem prioridade):

```sh
export RUSTTUBE_YOUTUBE_API_KEY="SUA_CHAVE_AQUI"
```

**Nunca faça commit da chave.** O diagnóstico mostra apenas se a chave existe.

Se o YouTube bloquear o `yt-dlp` com “confirm you’re not a bot”, configure
cookies locais (sem commitar) em `~/.config/rusttube/config.json`:

```json
{
  "youtube_api_key": "SUA_CHAVE",
  "ytdlp_raw_options": "cookies-from-browser=firefox"
}
```

Ou use um arquivo `cookies.txt`: `"ytdlp_raw_options": "cookies=/home/voce/cookies.txt"`.

As opções extras são validadas (pares `chave=valor` separados por vírgula, com
`\,` para vírgula literal) e o `diagnostico` mostra se estão configuradas ou
inválidas, sem exibir o valor.

### 5) Verificar ambiente e compilar

Antes de compilar, você pode conferir se o sistema tem as dependências e se a
configuração da API está ok:

```sh
./scripts/verificar-ambiente.sh
./scripts/verificar-ambiente.sh --no-color   # sem cores (também respeita NO_COLOR)
```

Depois:

```sh
cargo run -- interface
```

Para gerar um binário otimizado:

```sh
cargo build --release
./target/release/rusttube interface
```

### Scripts úteis

```sh
./scripts/validar.sh             # cargo fmt --check, clippy, testes e build
./scripts/validar.sh --release   # inclui build release
./scripts/instalar-local.sh      # instala em ~/.local sem sudo
./scripts/instalar-local.sh --uninstall
./scripts/empacotar.sh           # gera dist/rusttube_<versão>_<arch>.deb + checksums
shellcheck scripts/*.sh          # análise estática dos scripts (também no CI)
```

O CI (`.github/workflows/ci.yml`) roda `fmt`, `clippy`, `test`, `build --release`
e `shellcheck`, com cache de dependências (`Swatinem/rust-cache`). A suíte
também cobre a interpretação de argumentos do CLI (`tendencias`, `avancar`/
`voltar`) e a migração de inscrições antigas (formato só com URL).

### Comandos úteis

```sh
cargo run -- interface        # abre a interface gráfica
cargo run -- diagnostico      # verifica yt-dlp, mpv, curl, API e caminhos
cargo run -- tendencias 12    # lista tendências
cargo run -- categorias       # lista categorias de vídeo
cargo run -- buscar "linux"   # busca vídeos
cargo run -- tocar "https://www.youtube.com/watch?v=VIDEO_ID"
cargo run -- status           # mostra estado do player/mpv
cargo run -- pausar|continuar|alternar-pausa
cargo run -- avancar 10       # ou: voltar 10
cargo run -- volume 80
cargo run -- parar|sair
cargo run -- baixar "https://www.youtube.com/watch?v=VIDEO_ID"  # ~/Vídeos/RustTube
cargo run -- atualizar        # mostra como atualizar pelo código-fonte
```

### Atualizar

O projeto é distribuído pelo código-fonte, sem releases binárias assinadas.
Para atualizar, no diretório do repositório:

```sh
git pull
cargo build --release
```

O comando `rusttube atualizar` e o item **“Como atualizar”** no menu do app
mostram essa mesma instrução.

### Cota da API

A cota padrão é de **10.000 unidades por dia** para a maioria dos métodos, mais
**batidas separadas** de 100 `search.list` e 100 `videos.insert` por dia (cada
chamada desses dois custa 1):

| Chamada | Uso no RustTube | Custo |
| --- | --- | --- |
| `videos.list` (`chart=mostPopular`) | tendências | 1 |
| `videos.list` (por IDs) | detalhes (duração, views, ao vivo) | 1 |
| `videoCategories.list` | categorias | 1 |
| `channels.list` / `playlists.list` / `playlistItems.list` | canais/playlists | 1 |
| `search.list` | busca por termo | 1 (bucket próprio de 100 buscas/dia) |

Uma busca consome **1 chamada do bucket de buscas + 1 unidade geral** para os
detalhes (até 50 vídeos); cada página adicional gasta mais uma chamada. Quando a
API falha (cota, rede ou chave), a busca cai para o `yt-dlp`;
tendências/categorias dependem da API.

## Como usar a interface

- A janela abre maximizada, com tema escuro.
- A tela inicial mostra as **tendências do Brasil** (com filtro de categoria).
- A busca no topo aceita termos; o botão **Filtros** abre um único painel com
  todas as opções, com um badge indicando quantas estão ativas.
- O campo de busca sugere termos do YouTube e buscas recentes em seções
  separadas; use **↑/↓** para navegar, **Enter** para aceitar e **Esc** para
  fechar. O **×** (visível ao passar o mouse na linha) remove uma busca recente.
- Colar URL de vídeo (`watch`/`youtu.be`/`shorts`), playlist (`list=`), canal
  (`/channel/UC...`, `/@handle`, `/user/`, `/c/`) ou `@handle` na busca abre o conteúdo.
- Menu do topo (avatar): **Atualizar tendências**, **Histórico**,
  **Inscrições**, **Assistir depois**, **Vídeos recentes das inscrições**,
  **Voltar à posição da lista**, **Configurações…** e **Sair**.
- Em **Configurações…** você ajusta API do YouTube e região/idioma.
- A tela **Inscrições** lista os canais inscritos e traz os botões “Vídeos
  recentes” (feed agregado de todos os canais) e “Gerenciar inscrições”.
- A tela **Fila** (“Assistir depois”) mostra os vídeos enfileirados manualmente,
  permite tocar, reordenar, remover itens e limpar a fila.
- Clicar em um cartão abre o vídeo no modo **assistindo**: player à esquerda,
  detalhes/comentários abaixo e lista “A seguir”/resultados à direita.
- Vídeos com posição salva exibem “Continuar de mm:ss” no cartão; ao clicar, um
  diálogo pergunta se deseja continuar de onde parou ou começar do início. A
  barra do player também tem a opção “Começar do início” na engrenagem.
- Ao rolar os comentários, o vídeo recolhe para cima e libera a tela; voltar ao
  topo ou usar o botão de olho na barra do player reexibe o vídeo.
- A página de assistir mostra título, canal, views/data, likes/comentários
  (contagem pública), descrição (mostrar mais/menos), capítulos clicáveis e
  comentários públicos (ordem + respostas + “carregar mais”).
- Pesquisar enquanto assiste atualiza a coluna lateral sem parar o vídeo.
- A página do canal mostra avatar, inscritos, descrição, uploads, populares, playlists e seções.
- **F11** (ou botão na barra) alterna tela cheia; **Esc** sai da tela cheia.
- A tela de inscrições também permite adicionar/remover feeds RSS; a
  configuração de região/idioma fica em **Configurações…**.
- A **engrenagem** na barra do player abre as opções: qualidade, velocidade
  (0,25x–2x), pulo (5/10/15/30s), repetir vídeo, SponsorBlock, legendas/CC, canal do vídeo,
  adicionar a “Assistir depois”, próximo da fila, começar do início, log e parar.
- O player tem também botões de voltar/avançar, volume (0–130%, restaurado ao
  reabrir) e atalhos de teclado:
  `K`/Espaço pausa, `J/L` ±10s, `←/→` pulo, `↑/↓` volume, `M` mudo, `F` tela cheia, `0/Home` início.
- A qualidade vale para o próximo vídeo; velocidade e repetição são aplicadas
  na hora quando o mpv já está tocando.
- Falhas de busca/reprodução mostram o erro original e uma dica de correção.

## Arquitetura

RustTube é um app desktop Rust com UI em Qt6/QML (`qmetaobject`) e player embutido via `mpv`.

```text
┌──────────────────────────────────────────────────────────────┐
│                        RustTube                              │
│  gui/qml/Main.qml  (UI declarativa, tema, interações)        │
│          │  propriedades / sinais / slots Qt                 │
│  src/interface/   (Backend QObject: estado, ações, JSON)     │
│          │                    │                    │         │
│          │                    │                    │         │
│   YouTube Data API v3     yt-dlp/CLI           mpv (processo)
│  (busca, tendências,    (fallback de busca,   IPC JSON por
│   canais, playlists,     stream/legendas,     socket Unix;
│   metadados)              download)           embed X11 --wid)
└──────────────────────────────────────────────────────────────┘
```

**Camadas principais**
- **UI (`gui/qml/Main.qml`)**: layout, navegação, player visual, diálogos e binding com o backend Qt.
- **Backend da interface (`src/interface/`)**: modelo exposto ao QML (`mod.rs`), serialização JSON para a UI, listas/busca/canal/inscrições, reprodução/controles, diálogos e sugestões.
- **Fontes de dados (`src/youtube/`, `src/ytdlp.rs`, `src/fonte.rs`)**: a YouTube Data API v3 fornece tendências/busca/metadados quando há chave; o `yt-dlp` entra como fallback/apoio (busca sem API, stream, legendas).
- **Player (`src/player/`, `src/embutido.rs`)**: o `mpv` roda separado, controlado por IPC JSON (`$XDG_RUNTIME_DIR/rusttube-mpv.sock`); na interface o vídeo é embutido por janela filha X11 (`--wid`) quando o Qt está em `xcb` (X11/XWayland), com fallback para janela externa do `mpv` em Wayland nativo ou quando o embed falha. `src/embutido.rs` também classifica o backend gráfico (`x11`, `xwayland`, `wayland`, outro) para diagnóstico.
- **Persistência/local (`src/biblioteca.rs`, `src/configuracao.rs`)**: configurações, histórico, fila, inscrições RSS, cache de miniaturas/legendas e arquivos em XDG.

**Fluxos relevantes**
- Busca/tendências/canal: UI chama backend → backend consulta API/yt-dlp em thread → resultado é serializado para o QML.
- Reprodução: backend resolve URL/stream → inicia/comanda `mpv` por IPC → eventos do mpv atualizam estado/posição → histórico salva posição.
- Legendas: `yt-dlp` lista/baixa faixa → backend aplica no `mpv` via `sub-add`.
- Inscrições: RSS dos canais é lido/agregado localmente; feed agregado usa cache curto.

## Documentos

- [`README.md`](README.md): visão geral, instalação e uso.
- [`gui/qml/LEIAME.md`](gui/qml/LEIAME.md): guia da interface e dos
  controles.
- [`LICENSE`](LICENSE): licença MIT.

Os arquivos `PROCESSO.md` e `PROGRESSO.md` são documentos locais de trabalho e
não fazem parte do repositório.

## Componentes de terceiros

- **QuickJS** (Fabrice Bellard): https://bellard.org/quickjs/  
  Código em `third_party/quickjs/` (licença em `third_party/quickjs/LICENSE`). Pode ser usado como runtime JS leve para o `yt-dlp`.

## Licença

[MIT](LICENSE). Os arquivos de código-fonte Rust (`src/**/*.rs`) incluem cabeçalho `SPDX-License-Identifier: MIT`.

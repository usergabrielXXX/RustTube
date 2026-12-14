# RustTube

> **Aviso:** projeto em fase inicial. Ainda há bugs e muitas coisas para fazer/melhorar.

Player de YouTube leve para **Linux**, escrito em **Rust** com **GTK4 +
libadwaita via Relm4**. Tendências, busca e metadados vêm da **YouTube Data API
v3**; quando a API falha ou a cota acaba, a busca cai automaticamente para o
**yt-dlp**. A reprodução usa o **mpv** por streaming (VA-API), embutido na
janela em X11. Sem WebEngine, sem Electron; conta Google opcional (OAuth).

> **Status:** aplicativo funcional — interface gráfica com tendências, busca,
> modo “assistindo” (vídeo + coluna lateral), tela cheia, histórico,
> inscrições por RSS, SponsorBlock, download sob demanda e atualização pelo
> GitHub.

## Destaques

- **Leve:** sem navegador embutido; o app controla o `mpv` por IPC.
- **Player embutido:** vídeo dentro da janela (X11 `--wid`), com fallback para
  janela externa quando o embed não está disponível.
- **API oficial + fallback:** YouTube Data API v3 para tendências/busca;
  fallback automático para `yt-dlp` na busca.
- **Modo assistindo:** vídeo à esquerda e recomendações/resultados à direita;
  pesquisar durante a reprodução mantém o vídeo tocando.
- **Tela cheia:** F11 ou botão da barra; `Esc` sai da tela cheia.
- **Controles próprios:** barra com pausa, seek, volume, autoplay, SponsorBlock
  e tela cheia (sem OSC do mpv).
- **SponsorBlock:** pula trechos de patrocinador/autopromoção/interação via API
  do SponsorBlock (pode ser desligado).
- **Biblioteca local:** histórico e inscrições por RSS (sem login), salvos em
  `~/.config/rusttube/`.
- **Sugestões de busca:** dropdown com histórico local (ícone de relógio e
  botão de remover) e sugestões do YouTube; navegação por teclado e debounce de
  200 ms.
- **Interface polida:** grade virtualizada (`GtkGridView`) com colunas
  responsivas (2–5) e miniaturas 16:9, toasts do libadwaita para ações rápidas,
  e janelas nativas de “Atalhos do teclado” e “Sobre o RustTube”.
- **Opções do player (engrenagem):** qualidade (automática/720p/480p/360p/
  1080p/melhor), velocidade (0,5x–2x), repetir vídeo, SponsorBlock, abrir canal,
  próximo da fila, log do mpv e parar a reprodução.
- **Erros acionáveis:** falhas do yt-dlp/mpv mostram dica (anti-bot, 403,
  vídeo privado, rede, extração) e o log fica em `~/.cache/rusttube/mpv.log`.
- **Download opcional:** só por comando explícito, em `~/Vídeos/RustTube/`.


## Tutorial rápido (compilar e rodar)

### 1) Instalar dependências do sistema

No Debian/Ubuntu/Linux Mint:

```sh
sudo apt update
sudo apt install -y git curl build-essential pkg-config libgtk-4-dev libadwaita-1-dev mpv yt-dlp
```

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

### 5) Compilar e abrir

```sh
cargo run -- interface
```

Para gerar um binário otimizado:

```sh
cargo build --release
./target/release/rusttube interface
```

### Comandos úteis

```sh
cargo run -- diagnostico      # verifica yt-dlp, mpv, curl, API e caminhos
cargo run -- tendencias 12    # lista tendências
cargo run -- buscar "linux"   # busca vídeos
cargo run -- tocar "https://www.youtube.com/watch?v=VIDEO_ID"
cargo run -- baixar "https://www.youtube.com/watch?v=VIDEO_ID"  # ~/Vídeos/RustTube
```

### Conta Google/YouTube (opcional)

Login opcional para recursos da conta (canal autenticado, inscrições, avaliação/comentários). Sem login, o app segue funcionando normalmente.

```sh
export RUSTTUBE_GOOGLE_CLIENT_ID="SEU_CLIENT_ID.apps.googleusercontent.com"
cargo run -- conta entrar     # abre navegador (OAuth + PKCE, loopback local)
cargo run -- conta status
cargo run -- conta inscricoes
cargo run -- conta inscrever UC_x5XG1OV2P6uZZ5FSM9Ttw
cargo run -- conta gostei dQw4w9WgXcQ
cargo run -- conta comentar dQw4w9WgXcQ "ótimo vídeo"
cargo run -- conta sair
```

Veja todos os subcomandos com `cargo run -- conta`.

Na interface, use o menu do avatar → **Conectar conta Google**. As credenciais
também podem ficar em `~/.config/rusttube/config.json` (`google_client_id` e
`google_client_secret`); a variável de ambiente tem prioridade.

Configuração/detalhes: `docs/OAUTH-CONTA-YOUTUBE.md`. Tokens ficam no keyring do sistema (sem fallback em texto puro).

### Cota da API

A cota padrão é de **10.000 unidades por dia**:

| Chamada | Uso no RustTube | Custo |
| --- | --- | --- |
| `videos.list` (`chart=mostPopular`) | tendências | 1 |
| `videos.list` (por IDs) | detalhes (duração, views, ao vivo) | 1 |
| `videoCategories.list` | categorias | 1 |
| `channels.list` / `playlists.list` / `playlistItems.list` | canais/playlists | 1 |
| `search.list` | busca por termo | 100 |

Uma busca custa até **101 unidades** (busca + detalhes). Quando a API falha
(cota, rede ou chave), a busca cai para o `yt-dlp`; tendências/categorias
dependem da API.

## Assinatura das releases (mantenedor)

Chave pública do projeto: [`docs/rusttube-signing-public.asc`](docs/rusttube-signing-public.asc)  
Fingerprint: `93AAD0AEED2EC40FEA3ACBE0011C767A8FAC5E71`

Para gerar pacote assinado:

```bash
export RUSTTUBE_GPG_KEY=93AAD0AEED2EC40FEA3ACBE0011C767A8FAC5E71
./scripts/empacotar.sh
```

Isso gera `.deb`, `.deb.sha256` e `.deb.asc` (quando a chave estiver disponível). O app verifica SHA-256 e assinatura GPG (chave pública embutida) por padrão; para desativar exigência de assinatura: `RUSTTUBE_REQUIRE_SIGNATURE=0`.

## Como usar a interface

- A janela abre maximizada, com tema escuro.
- A tela inicial mostra as **tendências do Brasil**.
- A busca no topo aceita termos; filtros de busca ficam logo abaixo.
- O campo de busca sugere termos do YouTube e buscas recentes; use **↑/↓**
  para navegar, **Enter** para aceitar e **Esc** para fechar. O **×** remove
  uma busca recente.
- Colar URL de vídeo (`watch`/`youtu.be`/`shorts`) ou playlist (`list=`) na busca abre o conteúdo.
- Clicar em um cartão abre o vídeo no modo **assistindo**: player à esquerda,
  lista “A seguir”/resultados à direita.
- Pesquisar enquanto assiste atualiza a coluna lateral sem parar o vídeo.
- **F11** (ou botão na barra) alterna tela cheia; **Esc** sai da tela cheia.
- O menu dá acesso a histórico, inscrições RSS, atualização, configuração e sair.
- A **engrenagem** na barra do player abre as opções: qualidade, velocidade,
  repetir vídeo, SponsorBlock, canal do vídeo, fila, log e parar.
- A qualidade vale para o próximo vídeo; velocidade e repetição são aplicadas
  na hora quando o mpv já está tocando.
- Falhas de busca/reprodução mostram o erro original e uma dica de correção.

## Arquitetura

```
                        YouTube Data API v3
                     (tendências, busca, metadados)
                              ▲
                              │ HTTPS + X-Goog-Api-Key
┌────────────────────┐        │
│ RustTube (Relm4)   │────────┘
│ UI, fila, config   │
│                    │   fallback de busca   ┌──────────┐
│                    │──────────────────────>│  yt-dlp  │
│                    │   JSON IPC (socket)   └──────────┘
│                    │<────────────────────> ┌──────────┐
└────────────────────┘  X11 --wid (embed)     │   mpv    │──VA-API──> tela
                                             └──────────┘
```

O `mpv` roda em processo separado e é controlado por IPC JSON
(`$XDG_RUNTIME_DIR/rusttube-mpv.sock`). Na interface, o vídeo é embutido por uma
janela filha X11 (`--wid`); se o embed não for possível, o RustTube cai para a
janela externa do mpv.

Notas de desempenho:
- Tendências/busca pela API costumam responder rápido; miniaturas carregam em
  segundo plano.
- O atraso até o primeiro quadro costuma vir da extração do `yt-dlp` pelo mpv
  (alguns segundos por vídeo).

## Estrutura

```
src/
  main.rs            ponto de entrada e comandos do CLI
  atualizacao.rs     verificação/instalação de atualização via GitHub
  biblioteca.rs      histórico, inscrições RSS e preferências
  comando.rs         execução de programas externos
  configuracao.rs    chave da API, OAuth e caminhos XDG
  diagnostico.rs     verificação do ambiente
  embutido.rs        janela filha X11 para embed do mpv
  erro.rs            erros do aplicativo
  fonte.rs           escolha entre API e yt-dlp, miniaturas
  formato.rs         duração, visualizações e tempo relativo
  interface/         janela Relm4/GTK4, player e interações
    mod.rs           modelo/mensagens e ponto de entrada da UI
    atualizacoes.rs  processamento de mensagens (update)
    resultados.rs    lista/grade de vídeos e paginação
    cartoes.rs       cartões de vídeo e miniaturas
    topo.rs          barra superior, busca e menu do avatar
    barra.rs         barra do player e controles
    player_ui.rs     estado visual do player
    sugestoes_ui.rs  autocomplete da busca
    construcao.rs    montagem dos widgets
    dialogos.rs      diálogos/atalhos e estilo
    ajustes.rs       normalização de qualidade/velocidade
  player/            mpv, socket IPC, controles e observador
    mod.rs           estado do player e API interna
    processo.rs      inicialização do mpv
    controle.rs      comandos/consultas via IPC
    eventos.rs        leitura de eventos do mpv
    testes.rs        testes do player
  sponsorblock.rs    consulta de segmentos SponsorBlock
  sugestoes.rs       autocomplete público do YouTube
  video.rs           tipo comum `VideoResumo`
  youtube/           cliente da YouTube Data API v3
    mod.rs           API pública do módulo
    http.rs          chamadas HTTP
    parsers.rs       parsing de respostas
    miniaturas.rs    download/cache de miniaturas
    testes.rs        testes
  youtube_account/   conta Google/YouTube opcional (OAuth)
    mod.rs           fachada da conta
    auth/            OAuth PKCE, tokens e keyring
    api/             chamadas autenticadas à API
    erro.rs          erros da conta
    modelos.rs       modelos da conta
  ytdlp.rs           busca/download via yt-dlp
gui/relm4/
  estilo.css         tema escuro e layout
assets/              ícones/arte do app
scripts/             empacotamento .deb
```

## Documentos

- [`PROCESSO.md`](PROCESSO.md): escopo, decisões, fases e riscos.
- [`PROGRESSO.md`](PROGRESSO.md): diário de bordo com data, hora e fuso.

## Componentes de terceiros

- **QuickJS** (Fabrice Bellard): https://bellard.org/quickjs/  
  Código em `third_party/quickjs/` (licença em `third_party/quickjs/LICENSE`). Pode ser usado como runtime JS leve para o `yt-dlp`.

## Licença

[MIT](LICENSE). Os arquivos de código-fonte Rust (`src/**/*.rs`) incluem cabeçalho `SPDX-License-Identifier: MIT`.

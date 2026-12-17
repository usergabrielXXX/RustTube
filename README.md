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
- **Player embutido:** vídeo dentro da janela (X11 `--wid`), com fallback para
  janela externa quando o embed não está disponível.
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
- **Download opcional:** só por comando explícito, em `~/Vídeos/RustTube/`.


## Tutorial rápido (compilar e rodar)

### 1) Instalar dependências do sistema

No Debian/Ubuntu/Linux Mint:

```sh
sudo apt update
sudo apt install -y git curl build-essential pkg-config qt6-base-dev qt6-declarative-dev qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-window qml6-module-qtqml-workerscript libgl1-mesa-dev libx11-dev mpv yt-dlp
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

```
                        YouTube Data API v3
                     (tendências, busca, metadados)
                              ▲
                              │ HTTPS + X-Goog-Api-Key
┌────────────────────┐        │
│ RustTube (qmetaobject/Qt6)   │────────┘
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
- A rolagem da grade envia uma paginação por aproximação ao fim (o sinal
  `value_changed` do Qt dispara a cada pixel e é filtrado), evitando enfileirar
  centenas de mensagens no main loop.
- As fotos são aplicadas em lotes de quatro por frame, apenas nos cartões que
  ainda não têm imagem; a altura 16:9 das molduras é recalculada só quando a
  largura/colunas mudam.
- O guard de paginação é liberado pela geração da resposta, de modo que uma
  troca de busca/filtro durante uma carga não deixa “Carregar mais” inerte.
- O atraso até o primeiro quadro costuma vir da extração do `yt-dlp` pelo mpv
  (alguns segundos por vídeo).

## Estrutura

```
src/
  main.rs            ponto de entrada e comandos do CLI
  biblioteca.rs      histórico, fila, inscrições RSS e preferências
  comando.rs         execução de programas externos
  configuracao.rs    chave da API e caminhos XDG
  diagnostico.rs     verificação do ambiente
  embutido.rs        janela filha X11 para embed do mpv
  erro.rs            erros do aplicativo
  fonte.rs           escolha entre API e yt-dlp, miniaturas
  formato.rs         duração, visualizações e tempo relativo
  interface/         backend Qt/QML, player e interações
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
  ytdlp.rs           busca/download via yt-dlp
gui/qml/
  estilo.css         tema escuro e layout
assets/              ícones/arte do app
scripts/             utilitários (verificar ambiente, validar, instalar local, empacotar .deb)
```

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

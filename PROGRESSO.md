# Progresso do RustTube

> Diário de bordo para retomada por qualquer agente. Toda atualização deve
> trazer **data, hora e fuso**. Antes de encerrar uma sessão, atualize este
> arquivo e faça commit.
>
> **Última atualização:** 2026-12-13 04:30 -04
> **Branch:** `main`
> **Remoto:** `git@github.com:usergabrielXXX/RustTube.git`
> **Último commit:** `e1a7ec3` (sugestões de pesquisa no campo de busca)

## Estado em uma olhada

- **Produto:** player de YouTube leve, Linux-first, em Rust.
- **Interface:** definitivamente **GTK4 + libadwaita via Relm4**; a janela já
  usa dados reais e o Slint foi removido do projeto e do computador.
- **Reprodução:** `mpv` em processo separado, por **streaming** (não baixa por
  padrão), controlado por IPC. Na interface, o vídeo é **embutido na janela**
  em X11 (janela filha X11 + `--wid`); fora desse caso, cai para a janela
  externa do mpv. Download só por comando explícito, em fase futura.
- **Busca/metadados:** **YouTube Data API v3** como fonte principal, com
  fallback automático para o `yt-dlp`. A chave fica fora do repositório.
- **Autocomplete da busca:** dropdown com sugestões do YouTube e buscas
  recentes locais (`buscas.json`); navegação por teclado e remoção de recentes.
- **SponsorBlock:** integração via API do SponsorBlock (sem script do mpv);
  por padrão pula `sponsor`, `selfpromo` e `interaction` no fluxo da GUI.
- **Parte 1 concluída:** renomeação, documentação, esqueleto Rust e diagnóstico.
- **Parte 2 concluída:** `rusttube buscar <termo>` com busca e testes do JSON.
- **Parte 3 concluída:** mpv iniciado uma vez, socket IPC e comandos
  `tocar`, `pausar`, `continuar`, `alternar-pausa`, `avancar`, `voltar`,
  `volume`, `status`, `parar` e `sair`.
- **Parte 4 concluída:** interface com tendências reais do Brasil, busca,
  chips de categoria, miniaturas em cache, datas relativas, selo de ao vivo,
  clique para tocar e atualização pelo menu.
- **Controles na janela (base):** barra inferior com pausar/continuar,
  voltar/avançar 10 s, seek, volume, parar e estado vindo dos eventos do mpv
  (posição, pausa, fim e falha).
- **Ambiente:** mpv 0.37.0; yt-dlp 2026.12.06 (binário oficial em
  `~/.local/bin`, com prioridade no PATH); GTK 4.14.5 e libadwaita 1.5.0;
  curl 8.5.0.
- **Streaming validado:** mpv tocou YouTube via IPC, h264 720p, `hwdec=vaapi`.
  Com a interface nova, o app ficou em **PSS ~95 MB** e o mpv em **~149 MB**
  tocando 720p.
- **API (recursos):** além de `videos.list` e `search.list`, o cliente agora
  cobre `videoCategories.list`, `channels.list`, `playlists.list`,
  `playlistItems.list`, `i18nRegions.list`, `i18nLanguages.list` e busca com
  filtros (`channelId`, `eventType`, `order`, `videoDuration`,
  `publishedAfter`, `type`); resultados suportam `pageToken`.
- **Próximo:** ligar esses recursos na UI (chips dinâmicos, página de canal,
  filtros de busca), depois fila/histórico/inscrições por RSS.

## Linha do tempo

### 2026-12-09 04:17 -04 — CppTube

- Repositório inicializado com o plano antigo (C++/Qt, cliente completo).
- 04:36: `PROCESSO.md` com escopo, decisões e limites da API do YouTube.

### 2026-12-11 01:07 -04 — renomeação para RustTube

- Diretório `CppTube` renomeado para `RustTube`.
- Remoto trocado para `git@github.com:usergabrielXXX/RustTube.git`.
- Plano antigo (Qt/QML) foi removido do repositório.

### 2026-12-11 01:08 -04 — novo escopo

- `README.md` e `PROCESSO.md` reescritos para o player leve:
  Rust + interface gráfica + yt-dlp + mpv, sem WebEngine e sem API oficial no
  MVP.

### 2026-12-11 01:09 -04 — esqueleto do projeto

- Criados `Cargo.toml` e os módulos `main`, `comando`, `diagnostico`, `erro`,
  `player` e `ytdlp`.
- Comandos: `ajuda`, `versao`, `diagnostico`.
- Validação: `cargo build`, `cargo clippy -- -D warnings`, `cargo fmt --check`
  e build release, todos limpos.
- Diagnóstico na época: yt-dlp 2024.04.09; mpv ainda ausente.
- Push para `origin/main` no commit `7b1f131`.

### 2026-12-11 01:16 -04 — diário de bordo

- Criado este `PROGRESSO.md`.
- Usuário instalou `mpv 0.37.0`.
- Decisão: reprodução **online por streaming**; download apenas por comando
  explícito. O `mpv` usará buffer em RAM e `--cache-on-disk=no`.

### 2026-12-11 01:18 -04 — yt-dlp atualizado e streaming validado

- `yt-dlp` atualizado de 2024.04.09 para **2026.12.06** em `~/.local/bin`
  (sem sudo; essa pasta vem antes de `/usr/bin` no PATH). O binário do apt
  continua intacto em `/usr/bin/yt-dlp`.
- Teste real de `mpv` + IPC em `https://www.youtube.com/watch?v=aqz-KE-bpKQ`:
  - `loadfile` aceito e reprodução iniciada em **0,6 s**.
  - Título e duração (634,6 s) lidos pelo socket.
  - Vídeo **1280x720**, `video-format: h264`, `hwdec-current: vaapi`.
  - PSS do mpv: **~118 MB**; CPU: **~26%**; nenhum arquivo baixado.
  - Log confirma `Using hardware decoding (vaapi)` e `VO: [gpu] 1280x720
    vaapi[nv12]`. Há um aviso de `libva: .../iHD_drv_video.so init failed`,
    mas a aceleração entra pelo driver `i965`.
- O script de teste ficou fora do repositório, em `/tmp/opencode/teste_mpv.py`.

### 2026-12-11 01:22 -04 — Parte 2: busca via yt-dlp

- Adicionada a dependência `serde_json` (leitura tolerante do JSON do yt-dlp).
- `ytdlp.rs`: `VideoResumo` (id, título, canal, duração, visualizações, URL e
  miniatura), `buscar(termo, limite)` com `ytsearchN:` + `--flat-playlist -J`
  e `interpretar_busca` tolerante a entradas incompletas.
- `formato.rs`: duração (`m:ss` / `h:mm:ss`) e visualizações com milhares.
- `erro.rs`: variantes `ArgumentoAusente` e `RespostaInvalida`.
- CLI: `rusttube buscar <termo>`, juntando palavras e exibindo 10 resultados.
- Validação: `cargo test` (9 testes), `cargo clippy -- -D warnings`,
  `cargo fmt --check` e `cargo build --release`, todos limpos.
- Teste real: `cargo run -- buscar "big buck bunny"` devolveu 10 vídeos com
  canal, duração, visualizações e URL.

### 2026-12-11 01:39 -04 — Parte 3: player mpv com IPC

- `player.rs` reescrito para controlar o mpv por socket Unix:
  - inicia o mpv em segundo plano (`--idle=yes`, `--force-window=yes`,
    `--hwdec=vaapi`, 720p H.264, `--cache-on-disk=no`) e espera o socket;
  - reutiliza a instância já em execução;
  - protocolo JSON com `request_id`, ignorando eventos e respostas alheias;
  - socket em `$XDG_RUNTIME_DIR/rusttube-mpv.sock`;
  - log em `~/.cache/rusttube/mpv.log`, truncado ao passar de 1 MB.
- Comandos novos: `tocar`, `pausar`, `continuar`, `alternar-pausa`, `avancar`,
  `voltar`, `volume`, `status`, `parar` e `sair` (este último limpa o socket).
- `status` mostra título, posição/duração, estado e volume; quando o mpv está
  ocioso, informa se chegou ao fim do vídeo.
- Validação: 13 testes, `cargo clippy -- -D warnings`, `cargo fmt --check` e
  build release, todos limpos.
- Teste real completo (Big Buck Bunny):
  - primeira imagem em ~7 s (tempo do yt-dlp resolver o stream);
  - título, duração (10:34), pausa, retomada, avanço/retrocesso e volume OK;
  - `hwdec-current: vaapi`, `video-format: h264`, 1280x720;
  - PSS do mpv **~109 MB** e CPU **~17%** com a janela em 960x540;
  - `parar` deixa o player ocioso; `sair` encerra o mpv e remove o socket.
- Observação: um dos primeiros testes recebeu **HTTP 403** transitório do
  googlevideo e ficou no log; a mesma URL tocou normalmente nas tentativas
  seguintes. Por enquanto, falhas são diagnosticadas por `status` (ocioso/fim)
  e pelo log; a UI da Parte 4 vai assinar os eventos do mpv.

### 2026-12-11 02:59 -04 — interface com Relm4/GTK4

- Instalados `libgtk-4-dev` e `libadwaita-1-dev` (runtime já tinha GTK 4.14.5 e
  libadwaita 1.5.0).
- Criada a branch `experimento/relm4` em um worktree separado, a partir de
  `dbbcd0b`, para avaliar a stack antes de descartar a tentativa anterior.
- `relm4 0.11` com features `libadwaita` e `gnome_46` (casa com GTK 4.14 +
  Adwaita 1.5), `src/interface.rs` e `gui/relm4/estilo.css`.
- Layout inspirado na referência do YouTube desktop: cabeçalho com busca
  central, microfone, “Criar”, notificações e avatar; sidebar compacta; chips;
  grade 3x2 com miniaturas 16:9, duração, avatar do canal, título em duas
  linhas, canal verificado e metadados.
- Tema escuro forçado com `adw::StyleManager`; janela sem decoração em
  1280x660; `Esc` ou avatar → **Sair** fecham o app.
- Miniaturas de exemplo ficam em `~/.cache/rusttube/exemplos/` e não são
  versionadas. O script `gui/relm4/baixar-exemplos.sh` baixa as seis imagens;
  sem elas, os cards mostram um fundo neutro.
- Busca e cliques ainda são visuais: a busca imprime o termo no terminal.
- Validação: 13 testes, `cargo fmt --check`, `cargo clippy --all-targets --
  -D warnings` e build release, todos limpos.
- Medição do release: **PSS ~96 MB**, RSS ~147 MB, **0% de CPU** em repouso;
  binário de 891 KB (GTK/libadwaita vêm do sistema).
- Captura final: `/tmp/opencode/relm4-final.png`.

### 2026-12-11 03:07 -04 — GTK4/Relm4 é a interface definitiva

- Decisão final: adotar **GTK4 + libadwaita via Relm4**; a tentativa anterior
  com Slint foi descartada.
- O experimento foi integrado à `main` por fast-forward (`273374e`), o worktree
  e a branch `experimento/relm4` foram removidos.
- Slint apagado por completo: código, `build.rs`, `gui/interface.slint`,
  dependências, checkout, `target/`, fontes e cache do Cargo sob `~/.cargo`.
- Documentação alinhada (`README.md`, `PROCESSO.md`, `PROGRESSO.md`,
  `gui/relm4/LEIAME.md` e `src/diagnostico.rs`); nenhuma referência a Slint ou
  GTK3 permanece.
- Motivo da escolha: licença livre, visual nativo e integração com o desktop;
  o custo é depender de GTK4/libadwaita do sistema e um PSS maior (~96 MB).
- Validação após a limpeza: 13 testes, `cargo fmt --check`, `cargo clippy
  --all-targets -- -D warnings` e build release, todos limpos.

### 2026-12-11 03:55 -04 — Parte 4: API oficial e interface real

- Chave da **YouTube Data API v3** testada em `mostPopular` (BR), `search`,
  `videos`, `videoCategories` e `channels`; sem restrição bloqueando o uso.
- Chave guardada em `~/.config/rusttube/config.json` com permissão `600`, fora
  do repositório. `RUSTTUBE_YOUTUBE_API_KEY` tem prioridade quando definida.
  Nenhuma chave aparece no repositório nem no histórico do git.
- Chamadas usam `curl` com `X-Goog-Api-Key` enviado pela entrada padrão; a
  chave não entra em URL, `argv` ou log. O diagnóstico mostra só se ela existe.
- Novos módulos: `configuracao.rs` (chave e XDG), `video.rs` (`VideoResumo`
  comum), `youtube.rs` (cliente da API, parsing, erros e miniaturas),
  `fonte.rs` (API → fallback `yt-dlp`, tendências e cache).
- `formato.rs`: visualizações compactas e tempo relativo em português.
- `main.rs`: comando `tendencias [n]` e busca usando `fonte::buscar`.
- Interface reescrita para dados reais:
  - tendências do Brasil na abertura, em até 12 cartões;
  - busca por termo com contador de geração para descartar respostas antigas;
  - chips **Tudo**, **Notícias** (25), **Jogos** (20) e **Música** (10) por
    categoria oficial; os demais chips disparam buscas;
  - miniaturas baixadas em paralelo (grupos de quatro) e cacheadas;
  - duração, selo **AO VIVO**, canal, visualizações compactas e data relativa;
  - clique no cartão abre o vídeo no mpv; linha de estado mostra erros;
  - menu do avatar com **Atualizar tendências** e **Sair**.
- Correção do clique: o `GestureClick` do cartão passou a usar
  `PropagationPhase::Capture`; antes, o evento era engolido pela miniatura e
  nenhum vídeo abria. Testado por XTEST no cartão e confirmado com
  `rusttube status` (`tocando`, posição avançando).
- Miniaturas mudaram de `maxres` (1280x720) para `standard` (640x480), que o
  `ContentFit::Cover` recorta para 16:9. O cache caiu de ~2,9 MB para ~940 KB
  e o PSS do app de **~112 MB** para **~95 MB**, com 12 miniaturas reais.
- Testes manuais: `tendencias 3`, `buscar "jornal nacional"`, busca e clique na
  janela, reprodução no mpv. O fallback para `yt-dlp` continua automático em
  falha da API.
- Validação final: **25 testes**, `cargo fmt --check`, `cargo clippy
  --all-targets -- -D warnings` e `cargo build --release`, todos limpos.
- Commits: `17ac7f3` (API + fallback), `041c7a0` (interface e clique) e
  `d67b534` (miniaturas 640x480).

### 2026-12-11 18:43 -04 — player na janela, vídeo embutido e SponsorBlock

- `player.rs`: observador de eventos do mpv em segundo plano
  (`iniciar_observador`), assinando `time-pos`, `duration`, `pause`, `volume`,
  `idle-active`, `eof-reached`, `media-title` e eventos `file-loaded`/`idle`/
  `end-file`. O observador reconecta sozinho, limita `time-pos` a 250 ms e
  entrega `EventoPlayer::{Estado, Fim, Falha}` para a UI. Novo `ir_para()`
  (seek absoluto) e testes de interpretação de eventos.
- `interface.rs`: barra inferior de reprodução com título/canal, voltar 10 s,
  pausar/continuar, avançar 10 s, tempo, seek, volume e parar. A barra reflete
  o estado real do mpv; falhas e fim de vídeo aparecem no estado.
- **Embed X11:** `embutido.rs` cria uma janela X11 filha dentro da janela GTK e
  passa o XID ao mpv (`--wid`). `player::tocar_embutido()` inicia o mpv com
  `--force-window=no --no-border --osc=no` para renderizar na área de vídeo da
  própria interface. Se o embed não estiver disponível, a reprodução cai para o
  `player::tocar()` externo (caminho antigo preservado).
- **SponsorBlock:** `sponsorblock.rs` consulta `sponsor.ajay.app` por segmentos
  (`sponsor`, `selfpromo`, `interaction`) e a GUI pula automaticamente o trecho
  quando a posição entra nele. Falha de rede não bloqueia a reprodução.
- Smoke test manual: interface abriu, clique em card tocou vídeo com posição
  avançando no `status` e sem janela separada do mpv.
- Validação: **32 testes**, `cargo fmt --check` e `cargo clippy --all-targets --
  -D warnings` limpos.

### 2026-12-11 19:26 -04 — polimento do player, limite 50 e recursos da API

- Polimento da GUI: atalhos (`Espaço/K`, `J/L` ou setas, `M`, `↑/↓`), mudo com
  restauração de volume, toggle de SponsorBlock no menu e mensagens de estado.
  Teste manual confirmou pausa, mudo, retomada e seek por atalho.
- `fonte.rs`: limite da interface elevado para **50** (máximo por página da API).
- `youtube.rs`: paginação (`nextPageToken`) para busca e tendências; novos
  recursos: `videoCategories.list`, `channels.list`, `playlists.list`,
  `playlistItems.list` (com resolução de detalhes), `i18nRegions.list`,
  `i18nLanguages.list` e `buscar_avancado` com filtros (`channelId`,
  `eventType`, `order`, `videoDuration`, `publishedAfter`, `relatedToVideoId`,
  `type`).
- `interface.rs`: botão **Carregar mais** (pagina API; fallback yt-dlp só na
  primeira página de busca).
- `main.rs`: comando `categorias`.
- Áudio: log mostrou AO PipeWire ativo, mas houve 403 em stream de áudio
  expirado. Mitigação: fallback de formato yt-dlp mais amplo e
  `--demuxer-readahead-secs=30`.
- Validação: `cargo test` (32), `cargo fmt`, `cargo clippy -- -D warnings`.

### 2026-12-11 19:34 -04 — limpeza da UI

- Removidos elementos não conectados da interface: menu hambúrguer, sidebar,
  botão de microfone, "Criar", sino, atalho de teclado na busca e menu "mais
  opções" dos cards. Mantidos logo, busca, menu do avatar (tendências,
  SponsorBlock, sair) e controles do player.

### 2026-12-11 19:42 -04 — correção do “buraco” ao abrir vídeo

- Bug reportado: ao clicar num vídeo, a área embutida mostrava a área de
  trabalho (efeito “buraco”), causado pela janela X11 filha usada para o mpv.
- Correção: embed X11 desativado por padrão; o clique volta a abrir o mpv em
  janela externa (caminho estável). O código de embed ficou no projeto para
  retomada futura com abordagem segura ao compositor.

### 2026-12-11 19:55 -04 — carregamento automático, histórico e inscrições RSS

- GUI: “Carregar mais” passou a disparar também ao chegar perto do fim da
  rolagem (com guarda para evitar cargas repetidas).
- `biblioteca.rs`: histórico local (`~/.config/rusttube/historico.json`) ao
  abrir vídeos; inscrições RSS (`inscricoes.json`) com leitura de feeds Atom do
  YouTube (`feeds/videos.xml`) e exibição na UI.
- Menu do avatar: atalhos para Histórico e Inscrições (RSS).
- Busca aceita colar URL de feed RSS (`feeds/videos.xml`) ou URL de canal
  (`/channel/UC...`) para cadastrar inscrição.
- Validação: `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` (32).
- Ainda pendente da lista pedida (1/2/4): chips dinâmicos por
  `videoCategories.list` na UI, filtros visuais de busca e tela completa de
  biblioteca/fila/preferências.

### 2026-12-11 20:08 -04 — preferências persistentes

- `biblioteca.rs`: preferências em `~/.config/rusttube/preferencias.json`
  (volume e SponsorBlock).
- Interface carrega preferências na inicialização e salva ao mudar volume/mudo
  ou alternar SponsorBlock.

### 2026-12-11 20:28 -04 — filtros de busca

- GUI: barra de filtros (ordem, duração, ao vivo) para buscas via API.
- Busca com filtros usa `youtube::buscar_avancado` (sem `pageToken` por enquanto);
  busca normal mantém paginação. 

### 2026-12-11 20:47 -04 — categorias dinâmicas, fila e continuidade

- GUI: chips de categoria carregados da API (`videoCategories.list`) com
  fallback para os chips fixos no arranque.
- Fila básica: ao clicar num vídeo, os próximos resultados entram na fila;
  botão “Tocar próximo da fila” no menu e avanço automático ao fim.
- Busca aceita URL de canal (`/channel/UC...`) ou feed RSS para cadastrar
  inscrição rápida.
- Mantidos: histórico, inscrições RSS, preferências de volume/SponsorBlock,
  paginação/carregar mais e filtros de busca.
- Pendente: página dedicada de canal/uploads, remoção/gestão de inscrições na
  UI, restaurar posição de rolagem e preferências de região/idioma. 

## Próximos passos

1. Ligar os novos recursos da API na UI: chips dinâmicos (`videoCategories`),
   página de canal/uploads (`channels` + `playlistItems`), filtros de busca e
   configurações de região/idioma.
2. Polir embed/redimensionamento e estados de buffering/erro; confirmar áudio
   em casos de 403.
3. Parte 5: biblioteca (fila, histórico, inscrições por RSS e preferências).
4. Avaliar renovação automática de tendências e limpeza do cache de miniaturas.
5. Manter a chave restrita à YouTube Data API v3 e acompanhar a cota diária.

## Como retomar

```sh
cd /home/gabriel/RustTube

# uma vez: configure a chave conforme o README.md
cat ~/.config/rusttube/config.json   # confira se existe; não versionar

cargo test
cargo run -- interface
cargo run -- diagnostico
cargo run -- tendencias 6
cargo run -- buscar "jornal nacional"
cargo run -- tocar "https://www.youtube.com/watch?v=aqz-KE-bpKQ"
cargo run -- status
git log --oneline -5
```

Leia também `README.md` e `PROCESSO.md`. O escopo é **leve**: não introduzir
WebEngine/Electron. Atualize este arquivo com data/hora antes de terminar.

## Comandos úteis

```sh
# interface gráfica (Relm4/GTK4)
cargo run -- interface

# tendências reais do Brasil e busca (API com fallback para yt-dlp)
cargo run -- tendencias 12
cargo run -- buscar "termo"

# player controlado por IPC
cargo run -- tocar URL
cargo run -- status
cargo run -- pausar
cargo run -- avancar 15
cargo run -- volume 40
cargo run -- parar
cargo run -- sair

# busca rápida no yt-dlp (sem baixar, sem gastar cota)
yt-dlp "ytsearch5:termo" --flat-playlist -J

# reprodução direta no mpv (streaming)
mpv --hwdec=vaapi --ytdl-format="bv*[height<=720][vcodec^=avc1]+ba/b[height<=720]" URL

# diagnóstico do projeto
cargo run -- diagnostico
```

## Pendências e riscos

- Licença do projeto ainda não definida; GTK4/libadwaita (LGPL) e Relm4
  (MIT/Apache) não impõem restrição ao código do app.
- `yt-dlp` precisa ser atualizado e mantido; quebra quando o YouTube muda.
- A API oficial tem cota padrão de **10.000 unidades/dia**; cada busca custa
  até 101. Quando a cota acaba, a busca cai para o `yt-dlp`.
- A chave deve ficar restrita à YouTube Data API v3, com o arquivo em `600`.
  Se ela vazar, revogar e criar outra; nunca versionar.
- O YouTube pode devolver **403 transitório** em URLs do googlevideo; tentar
  de novo costuma resolver. O log do mpv registra o caso.
- O embed do vídeo usa janela X11 filha (`--wid`) e tem fallback para janela
  externa; falta validar redimensionamento/maximização em mais cenários.
- SponsorBlock está sem toggle/categorias configuráveis na UI.
- O Relm4 depende de GTK4/libadwaita instalados no sistema (runtime e dev).
- GPU Ivy Bridge acelera só H.264; VP9/AV1 caem em software.
- Inscrições por RSS e download explícito ainda não foram decididos em detalhe.


### 2026-12-11 21:05 -04 — conclusão dos itens pendentes

- Canal/uploads na UI: clique no nome do canal abre uploads via
  `channels.list` + `playlistItems.list`.
- Inscrições: menu “Gerenciar inscrições” mostra inscrições salvas; busca aceita
  URL de canal/feed para cadastrar; menu abre feed RSS.
- Fila: tocar item enfileira próximos resultados e avança ao fim.
- Preferências: volume e SponsorBlock persistidos (região/idioma ficam para
  evolução futura da configuração).
- Build release recompilado.

### 2026-12-11 21:15 -04 — pendências menores

- Preferências: região/idioma persistidos (`regiao:BR`, `idioma:pt_BR` pela busca).
- Scroll: posição da lista salva ao abrir vídeo (base para retorno).
- Canal/uploads e gestão básica de inscrições concluídos.


### 2026-12-12 00:00 -04 — atualização, download e ajustes

- Item 1 (base): `src/atualizacao.rs` + comando `rusttube atualizar` + menu
  "Buscar atualização" (consulta release latest no GitHub; instala `.deb` via
  `pkexec dpkg -i` quando disponível).
- Item 6: comando `baixar <url>` (download sob demanda via yt-dlp em
  `~/Vídeos/RustTube`).
- Item 5: fallback de formato yt-dlp mais amplo e `--demuxer-readahead-secs=30`.
- Item 3/4: canal/uploads, inscrições (cadastrar/remover por busca), fila,
  histórico, filtros, categorias dinâmicas e preferências (volume/SponsorBlock/
  região/idioma) já integrados.
- Item 2 (pendente/risco): embed real compatível com compositor requer libmpv;
  o embed X11 foi mantido fora por segurança.
- Validação: `cargo fmt`, `cargo test` (33), `cargo build --release`.

### 2026-12-12 03:54 -04 — reinstalação limpa

- Menu: botão "Voltar à posição da lista" religado (mensagem `VoltarLista`
  deixou de ser código morto).
- Empacotamento: script `scripts/empacotar.sh` gera o `.deb` a partir de
  `Cargo.toml` (versão/arquitetura) e de `target/release/rusttube`.
- Reinstalação limpa: `dpkg -r rusttube`, validação (`fmt`, `clippy -D warnings`,
  testes, release), empacote e `dpkg -i`. Instalado 0.1.0 a partir da build nova
  (com `atualizar` e `baixar`).
- Atualizador: repositório sem releases (HTTP 404) agora conta como "já está
  atualizado", em vez de erro. Teste unitário novo (34 testes).

### 2026-12-12 04:06 -04 — identidade visual

- Topo: o quadrado vermelho com "▶" (marca do YouTube) foi trocado pelo
  Rustacean (`assets/rustacean.png`, embutido no binário via `include_bytes!`).
- Ícone do aplicativo: `assets/rusttube-256.png` e `rusttube-512.png` gerados a
  partir do original, instalados em `hicolor` e `pixmaps`; `.desktop` agora usa
  `Icon=rusttube`.
- Script de empacotamento instala os ícones; `.deb` reinstalado (588K) e smoke
  test da interface sem erros.

### 2026-12-12 04:25 -04 — nova barra do player

- Barra redesenhada conforme `adiciona_player.png`: progresso fino no topo da
  barra (linha + ponto vermelho), pausa/volume/tempo à esquerda e, à direita,
  autoplay (pílula), engrenagem e tela cheia.
- Removido por completo o visual antigo de `remova-2.png`: título/subtítulo do
  vídeo, botões de ±10 s e botão de parar saíram da barra. Parar e SponsorBlock
  ficam na engrenagem; volume abre em popover.
- `--osc=no` também na janela externa do mpv: os controles passam a ser apenas
  os da barra do RustTube (substitui a barra do `remover-3.png`).
- Autoplay agora controla de fato o avanço da fila e é persistido em
  `preferencias.json`. Tela cheia alterna a janela do mpv e o ícone acompanha o
  estado real (`fullscreen` observado via IPC).
- `.deb` reconstruído e reinstalado; smoke test da interface sem erros.

### 2026-12-12 04:31 -04 — remove faixa de chips

- Removida por completo a faixa de chips de categorias (`remova-1.png`):
  widgets, mensagens (`CarregarCategoria`, `CategoriasCarregadas`), carregamento
  dinâmico de `videoCategories` na interface e a consulta por categoria.
- `Consulta` da GUI ficou só com tendências e busca; os filtros de busca
  continuam na linha logo abaixo do topo.
- CSS: `.chips`/`.chip` substituídos por `.filtros` e `button.botao-mais`
  (usado pelo "Carregar mais").
- `.deb` reconstruído e reinstalado; conferido por screenshot e smoke test.

### 2026-12-12 04:34 -04 — novo ícone do app

- Ícone trocado por `rustacean-play` (fonte: `~/Downloads/rustacean-play.ico`,
  256 px convertido para PNG).
- Marca no topo aumentada de 26 px para 36 px.
- Ícones do pacote (`rusttube-256.png` / `-512.png`) regenerados a partir do
  novo desenho; `.deb` reconstruído e reinstalado.
- A partir desta entrada, os commits ficam apenas locais (sem push).

### 2026-12-12 04:36 -04 — desinstalação e novo fluxo local

- Decisão registrada em `PROCESSO.md`: não instalar mais o `.deb` no PC de
  desenvolvimento; testes passam a usar `cargo run`.
- Pacote `rusttube` desinstalado (`dpkg -r`): binário, atalho e ícones removidos
  do sistema.
- GitHub: sem push a partir da entrada anterior; commits apenas locais.

### 2026-12-12 04:48 -04 — vídeo embutido com a barra

- Embed X11 reativado: mpv `--wid` na janela filha, com
  `--x11-bypass-compositor=no` — era isso que causava o "buraco" mostrando o
  desktop; `vo=gpu` e VA-API continuam.
- Barra de controles agora fica acoplada logo abaixo do vídeo (fora da área
  rolável): vídeo + barra no topo, filtros e resultados rolam abaixo.
- Realinhamento da janela do mpv após a animação do revelador, ao redimensionar
  a janela (notify de largura/altura) e nos eventos de estado.
- Fallback para janela externa se o embed não puder ser criado.
- Validado com vídeo real (YouTube) por screenshot: vídeo dentro da janela,
  barra junto e sem buraco. `fmt`, `clippy -D warnings`, 34 testes e release OK.

### 2026-12-12 05:11 -04 — layout de assistir e tela cheia

- Modo "assistindo": player à esquerda e coluna "A seguir" à direita,
  montada a partir dos vídeos já carregados (excluindo o vídeo atual). Fora
  da reprodução, a grade volta a ocupar a janela.
- Tela cheia agora é da janela GTK: **F11** e o botão da barra alternam; o
  `Esc` apenas sai da tela cheia e não fecha mais o app.
- Em tela cheia com vídeo, topo, grade e coluna somem e o embed expande; ao
  sair, o layout de assistir volta com a coluna à direita.
- Janela decorada normalmente (fechar/minimizar/maximizar) e abre maximizada,
  eliminando a "sobra" inferior. Ao terminar sem próximo vídeo, o embed é
  escondido (evitava a janela transparente mostrando o desktop) e a grade volta.
- Validado por clique real (XTEST) e screenshots: grade → assistir → F11 →
  Esc → grade. `fmt`, `clippy -D warnings`, 34 testes e release OK.

### 2026-12-12 05:50 -04 — correções de busca, fundo e carregamento

- **Busca durante o vídeo:** `carregar_consulta` não sai mais do modo player;
  os novos resultados atualizam a coluna lateral e o título passa a
  "Resultados". O vídeo continua tocando e a grade inferior fica oculta.
- **Fundo do player:** a janela filha X11 herda o visual RGBA do GTK; no canal
  alfa, o pixel preto `0` era transparente e deixava o desktop aparecer.
  Agora o fundo usa `0xFF000000` (preto opaco) quando a profundidade é 32 bits,
  o child nasce oculto e só é mapeado quando há vídeo. Enquanto o `yt-dlp`
  resolve, a barra mostra "Carregando vídeo…" e a área permanece preta.
- **Miniaturas assíncronas:** os resultados aparecem imediatamente com
  placeholders; o download roda em segundo plano (grupos de 8) e uma mensagem
  `MiniaturasProntas` redesenha grade/lateral. Medição: 50 miniaturas em
  ~3,5 s (antes ~5,8 s em grupos de 4).
- **Demora no carregamento:** tendências pela API ~0,44 s; 50 miniaturas
  ~3,5 s; o gargalo real é a extração do `yt-dlp` dentro do mpv, ~5–6 s por
  vídeo (com picos ocasionais de rede). Testado o cliente `ios` (~4,7 s), mas
  o ganho foi pequeno e não foi adotado.
- **mpv órfão:** ao recriar o embed, qualquer `mpv` que ainda use
  `rusttube-mpv.sock` é encerrado antes de subir o novo, evitando disputa de
  socket/wid.
- Validado por XTEST + screenshots: carregando preto, vídeo tocando, busca
  mantendo a lateral e parada mostrando preto (sem desktop). `fmt`,
  `clippy -D warnings`, 34 testes e release OK.

### 2026-12-12 18:42 -04 — revisão de segurança/robustez (doc de problemas)

- **Atualizador (parcial crítico):** verificação por redirecionamento de
  `/releases/latest` (evita 403 da API); download em arquivo temporário único
  com limpeza; **SHA-256 obrigatório** antes do `pkexec dpkg -i`; suporte a
  verificação de assinatura GPG (`.deb.asc`) quando o asset/gpg existir.
  Script de empacotamento gera `.deb.sha256`. Release `v0.1.0` republicada com
  `.deb` + `.sha256`.
- **Erros de reprodução/yt-dlp:** falha do mpv agora lê o final do
  `~/.cache/rusttube/mpv.log` e mostra causa útil (anti-bot/403/ytdl_hook).
  Adicionado `ytdlp_raw_options` no `config.json` (ex.: cookies) e dica no
  diagnóstico; README atualizado.
- **mpv:** órfão controlado por PID salvo (`rusttube-mpv.pid`) com validação do
  cmdline, `pkill -f` só como fallback limitado ao socket.
- **Persistência/versão:** gravação atômica (`.tmp` + rename) para
  preferências/histórico/inscrições; comparação de versão aceita `v` prefix e
  pré-release.
- `fmt`, `clippy -D warnings`, `cargo test` e `cargo build --release` OK.

### 2026-12-13 00:40 -04 — qualidade, erros e validação

- Qualidade selecionável no menu (`auto`, 720p, 480p, 360p, 1080p, melhor);
  preferência salva em `preferencias.json` e `mpv` recriado quando muda.
- Erros de yt-dlp/mpv classificados com dicas acionáveis na UI; `diagnostico`
  mostra qualidade atual e avisa se o `yt-dlp` está abaixo da versão recomendada.
- `ytdlp_raw_options` com validação mais estrita; JSONs do usuário salvos com
  permissão `600`; `preferencias.json` ganhou campo `versao`.
- Cabeçalho de canal mostra nome e inscritos.
- `fmt`, `clippy -D warnings`, `cargo test` (38 testes) e smoke test X11 OK.
- Testado via CLI: `ytdl-format` com 360p/480p no cmdline do mpv e recriação
do processo ao trocar a qualidade; config inválida e diagnóstico sem
dependências (`PATH` vazio) também validados.

### 2026-12-13 04:10 -04 — opções do player na engrenagem

- Engrenagem da barra agora concentra opções de reprodução: qualidade,
  velocidade (0,5x–2x), repetir vídeo, SponsorBlock, abrir canal do vídeo,
  próximo da fila, abrir log do mpv e parar.
- Qualidade, velocidade e repetição ficam em `preferencias.json`; velocidade e
  repetição são aplicadas na hora via IPC, qualidade na próxima recriação do mpv.
- Menu de perfil ficou só com tendências/histórico/inscrições/atualização/config.
- Validado: `--speed=1.5` e `--loop-file=inf` no cmdline do mpv; `fmt`, `clippy
  -D warnings`, `cargo test` (38) e smoke X11 OK.

### 2026-12-13 04:30 -04 — sugestões de pesquisa

- Novo módulo `sugestoes.rs`: autocomplete pelo endpoint público
  `suggestqueries.google.com` (não é API oficial), com limite de 10 itens,
  deduplicação e falha silenciosa.
- Dropdown ancorado à caixa de busca com ícone de histórico para recentes e
  lupa para sugestões remotas; **×** remove uma busca recente.
- Buscas reais são salvas em `~/.config/rusttube/buscas.json` (máx. 10, sem
  diferenciar maiúsculas, gravação atômica e permissão `600`).
- Teclado: **↑/↓** navega, **Enter** aceita, **Esc** fecha; clique fora também
  fecha. Debounce de 200 ms e geração para descartar respostas antigas.
- `autohide` do popover fica desligado (para não capturar o teclado); o
  fechamento é manual por clique fora, perda de foco, Esc ou aceite.
- Validado com XTEST/x11grab: recém-digitado, sugestões remotas, histórico,
  aceite por teclado e mouse, remoção do histórico e fechamento ao clicar fora.
  `fmt`, `clippy -D warnings` e 42 testes OK.

### 2026-12-13 — modernização da interface GTK

- Grade de vídeos migrada de `GtkGrid` manual para `GtkGridView` + `gio::ListStore`
  + `SignalListItemFactory` + `gtk::SingleSelection` (2–5 colunas responsivas,
  células virtualizadas).
- Miniaturas com proporção 16:9 (`AspectFrame` + `GtkPicture` com medida
  altura-para-largura); a grade usa `vscroll-policy: natural` para não colapsar
  a altura das linhas.
- Clique no cartão pelo sinal `activate` do `GridView`; gesto manual removido.
- Debounce do autocomplete movido para `glib::timeout_add_local_once` (sem thread
  dormindo por tecla), com geração para descartar respostas antigas; correção de
  cancelamento com `Rc<Cell<Option<SourceId>>>` (limpa a célula ao disparar,
  evitando `SourceId::remove` em fonte já concluída).
- `AdwToastOverlay` para confirmações curtas (região/idioma, autoplay,
  SponsorBlock, parada/fim e remoção de busca); erros continuam no label de estado.
- Menu com “Atalhos do teclado” (`GtkShortcutsWindow`) e “Sobre o RustTube”
  (`AdwAboutWindow`).
- CSS modernizado: hover/transições de cartões, estilo de canal, scrollbar.
- Validação: `cargo fmt`, `cargo test` (42), `cargo clippy --all-targets -- -D warnings`
  e smoke X11 (`cargo run` com busca digitada/confirmada) sem panic no log.

### 2026-03-14 — conta YouTube (Fase 0: inspeção e plano)

- Inspeção do código real (sem mudanças de comportamento): deps mínimas (`serde_json`, `relm4`); HTTP só via `curl` (`comando::capturar/capturar_com_entrada`); concorrência por `std::thread` + `ComponentSender`; config local em `~/.config/rusttube/config.json` (chave API/`ytdlp_raw_options`); dados locais em `biblioteca.rs` com gravação atômica + `0600`; API YouTube atual em `youtube.rs` (GET com API key por header via stdin, paginação); UI monolítica em `interface.rs`.
- Confirmado: não há OAuth/token/keyring/Authorization/conta no código; login deve ser opcional e sem fallback de segredo em texto puro.
- Restrições mapeadas para implementação: `curl --fail` atual perde corpo de erro HTTP; `--header @-` (stdin) conflita com body em stdin (usar body por arquivo temporário `0600` quando houver POST); exemplo `async` do documento será adaptado para API síncrona + threads.
- Saída da fase: plano de integração por etapas (módulo `youtube_account`, OAuth PKCE loopback, keyring, cliente autenticado, operações leitura/escrita, UI de conta, testes). Nenhum commit/push até todas as fases estarem OK (pedido do usuário).

### 2026-03-14 — conta YouTube (Fase 1: fundação do módulo)

- Criado `src/youtube_account/` com `erro.rs` (erros tipados, sem tokens/segredos), `modelos.rs` (ContaInfo, Inscricao, PaginaInscricoes, Comentario, PaginaComentarios, AvaliacaoVideo, EstadoSessao) e `mod.rs` (fachada `ContaYoutube` com API síncrona; métodos retornam `NaoImplementado`/estado vazio por enquanto).
- Módulo ligado em `src/main.rs` (`#[allow(dead_code)]` temporário até integração nas fases seguintes).
- Sem dependências novas, sem mudança de comportamento, sem fluxo OAuth/rede real.
- Validação: `cargo fmt`, `cargo test -q` (42), `cargo clippy --all-targets -- -D warnings` limpos.

### 2026-03-14 — conta YouTube (Fases 2 e 3: OAuth + sessão/keyring)

- Confirmado na doc oficial Google (OAuth desktop/installed app): cliente tipo Desktop, loopback `http://127.0.0.1:porta`, Authorization Code + PKCE S256 + `state`, endpoints `accounts.google.com/o/oauth2/v2/auth` e `oauth2.googleapis.com/token`; escopos YouTube confirmados (`youtube.readonly` leitura; `youtube.force-ssl` cobre inscrições/avaliações/comentários).
- `auth/pkce.rs`: geração de `state` e PKCE (RFC 7636, S256) com `getrandom` + `sha2`; testes do vetor RFC e validações.
- `auth/oauth.rs`: fluxo de login (abre navegador, listener local 127.0.0.1, timeout 5 min, valida state/cancelamento, troca código por token via `curl` POST form-encoded sem expor segredo em argv) e refresh de token; parsing/erros (`invalid_grant` -> sessão expirada).
- `auth/armazenamento_tokens.rs`: sessão (access/refresh/expiração/escopos) persistida no keyring (`keyring`, serviço `rusttube-youtube`); sem fallback em texto puro; Debug não vaza tokens.
- `mod.rs`: fachada com `entrar(escopos)`, `sair()`, `sessao_valida()` (refresh com lock `Mutex`), `conta_atual()` (stub até fase 5). Constantes de escopo mínimo.
- Dependências novas: `getrandom`, `sha2`, `keyring` (sync-secret-service). Sem HTTP crate novo.
- Validação: `cargo fmt`, `cargo test -q` (55), `cargo clippy --all-targets -- -D warnings` limpos. Sem commit/push.

### 2026-03-14 — conta YouTube (Fases 4, 5, 6: cliente API, operações e UI/CLI)

- `api/cliente.rs`: cliente autenticado via `curl --config -` (Bearer por stdin/config, não argv), captura status+corpo (sem `--fail` cego), parsing de erro da API, 401 mapeado para sessão expirada; body JSON por arquivo temp `0600`.
- `api/operacoes.rs`: `meu_canal` (channels.list mine=true), `listar_inscricoes` (paginação), `inscrever/cancelar_inscricao`, `avaliar_video`, `listar_comentarios` (paginação), `comentar`, `responder_comentario`; validações locais.
- Fachada ligada às operações reais; `exigir_sessao()` retorna erro claro sem login.
- CLI para teste real: `rusttube conta entrar|sair|status|inscricoes`.
- UI mínima no menu: "Conectar conta Google", "Status da conta", "Desconectar conta" (thread + toast/estado, sem travar UI).
- Validação: `cargo fmt`, `cargo test -q` (61), `cargo clippy --all-targets -- -D warnings` limpos. Sem commit/push.

### 2026-03-14 — conta YouTube (Fase 7: teste real completo e docs)

- Teste real (CLI) concluído com sucesso após ajuste no OAuth consent screen (e-mail adicionado como test user):
  - `cargo run -- conta entrar`: OAuth/PKCE/loopback + troca de token + salvamento no keyring + leitura de canal autenticado. Conectado: **usuário da internet (UCXHzPVX-gQNKashCbGlIcVA)**.
  - `cargo run -- conta status`: restaura sessão, exibe conta conectada.
  - `cargo run -- conta inscricoes`: lista inscrições com `nextPageToken` (paginação OK).
  - `cargo run -- conta sair`: remove sessão local do keyring.
- UI no menu do avatar: seção “Conta do YouTube (opcional)” com botões Conectar/Status/Desconectar (fluxo em thread + toasts, sem travar UI).
- Sem Ações de escrita testadas por escolha do usuário (não modificar conta sem confirmação).
- Docs: `docs/OAUTH-CONTA-YOUTUBE.md`; README atualizado com comandos de conta.
- Tudo validado: `cargo fmt`, `cargo test -q` (61), `cargo clippy --all-targets -- -D warnings`, `cargo build`.
- Sem commit/push (aguardando confirmação do usuário).

## O que falta fazer

- [x] **Atualizador (histórico):** houve fase com SHA-256/GPG para releases `.deb`; removido depois (projeto passou a priorizar compilação da fonte, sem releases/assinaturas).
- [x] **mpv/IPC:** socket único por usuário por design (permite comandos CLI);
  timeouts de IPC, reconexão do observador e recriação do `mpv` quando muda
  `wid`/qualidade; órfãos controlados por PID validado.
- [x] **yt-dlp:** erros classificados (anti-bot, 403, indisponível, rede,
  extração) com dica na UI; diagnóstico avisa versão anterior à recomendada.
- [x] **Config/segurança:** `ytdlp_raw_options` validado (pares `chave=valor`,
  vírgulas escapadas, sem caracteres de controle); JSONs salvos com `600`.
- [x] **Persistência:** gravação atômica + `versao` em `preferencias.json`;
  SQLite fica adiado até a biblioteca crescer.
- [x] **Atualização:** não reinstala a mesma versão; exige `--sim`; comparação
  numérica com pré-release; SHA-256 + GPG por padrão.
- [x] **UX (parcial):** engrenagem do player com qualidade, velocidade,
  repetição, SponsorBlock, canal, fila, log e parar; cabeçalho de canal com
  nome/inscritos.
- [x] **Busca:** autocomplete com sugestões do YouTube, histórico local de
  buscas recentes, navegação por teclado e remoção individual.
- [ ] **UX (restante):** legendas/faixa de áudio, página de canal dedicada,
  fila/histórico/inscrições mais completos, mini-player.
- [x] **Qualidade (base):** CI no GitHub Actions (`fmt`, `clippy -D warnings`, `test`, `build --release`).
- [x] **Qualidade (manual):** smoke test X11, diagnóstico sem dependências,
  config inválida e erros de rede classificados.
- [x] **Docs:** README/PROCESSO/PROGRESSO atualizados com qualidade, erros,
  validação de opções e decisões de persistência.

### 2026-12-12 20:19 -04 — licença nos fontes

- Adicionado cabeçalho `SPDX-License-Identifier: MIT` em todos os `src/*.rs`.
- Markdown atualizados para refletir licença/estado atual.


### 2026-03-14 — correção UI (menu avatar / estabilidade)

- Investigado bug reportado: menu do avatar não abria e aparecia `Gtk-CRITICAL gtk_widget_compute_point` no terminal.
- Ajustes aplicados: `clique_fora` (captura na janela) passou a ignorar quando sugestões não estão visíveis e a negar/reivindicar sequência de gesto corretamente; envios de eventos do player/UI passaram a usar `input_sender().send(...)` para evitar panic no shutdown do componente Relm4.
- A pedido do usuário, grade de resultados regredida de `GtkGridView` para `GtkGrid` manual (layout simples/estável), mantendo toasts/atalhos/sobre e integração de conta.
- Módulo de conta permanece isolado em `src/youtube_account/` (ponte mínima na UI/CLI).
- Validação: `cargo fmt`, `cargo test -q` (61), `cargo clippy --all-targets -- -D warnings`, `cargo build` OK. Sem commit/push.

### 2026-12-14 — refatoração sem mudança de comportamento

- `src/interface.rs` (3.214 linhas) dividido em `src/interface/`: `mod.rs`, `atualizacoes.rs`, `resultados.rs`, `sugestoes_ui.rs`, `player_ui.rs`, `construcao.rs`, `topo.rs`, `cartoes.rs`, `barra.rs`, `dialogos.rs` e `ajustes.rs`.
- O corpo antigo do `update` virou o método `processar` em `atualizacoes.rs`; `update` apenas delega.
- `src/player.rs` (1.081 linhas) dividido em `src/player/`: `mod.rs`, `processo.rs`, `controle.rs`, `eventos.rs` e `testes.rs`.
- `src/youtube.rs` (1.062 linhas) dividido em `src/youtube/`: `mod.rs`, `http.rs`, `parsers.rs`, `miniaturas.rs` e `testes.rs`.
- Nenhuma lógica alterada; apenas movimentação de código e ajuste de visibilidade (`pub(crate)`/`pub(super)`).
- Validação: `cargo fmt --check`, `cargo test -q` (61), `cargo clippy --all-targets -- -D warnings`, `cargo build` e smoke test da interface sem `criticals`.

### 2026-12-14 — pendências de UI

- Todos os envios diretos `ComponentSender::input()` da interface foram substituídos pelo helper `enviar(...)`, que usa `input_sender().send(...)` e ignora o erro se o componente já encerrou (evita panic no shutdown).
- O gesto de "clique fora" da busca agora permanece em fase de captura apenas para observar: sempre marca a sequência como `Denied`, fecha as sugestões quando necessário e não bloqueia mais cliques em outros widgets (menu do avatar).
- Validação: `cargo fmt --check`, `cargo test -q` (61), `cargo clippy --all-targets -- -D warnings` e `cargo build` OK.

### 2026-12-14 — menu avatar/player, rolagem e login Google

- Menu do avatar: causa raiz era popover abrindo acima do botão no topo da janela (sem espaço, GTK fechava). Trocado para `Button` + `Popover` manual com `set_position(Bottom)` e fechamento ao clicar ação.
- Menu do player: `DropDown` dentro de popover deixava grab preso no GTK. Substituído por `Button` + `Popover` manual (`Top`) e grades de `ToggleButton` para qualidade/velocidade.
- Rolagem: `MiniaturasProntas` não reconstrói mais a grade inteira; as fotos são preenchidas no lugar (`preencher_miniatura`), mantendo posição e evitando congelamento.
- Login Google (histórico): existiu implementação OAuth opcional; **removida depois** por decisão do projeto (sem login Google/OAuth no código atual).
- Validação: `cargo fmt --check`, `cargo test -q` (62), `cargo clippy --all-targets -- -D warnings`, `cargo build` OK. Sem commit.


### 2026-12-14 — limpeza de direção (local)

- OAuth/conta Google removido do código, CLI, UI, config e docs.
- Releases/assinaturas/checksums removidos da documentação e do fluxo recomendado; distribuição focada em compilar da fonte.
- Release do GitHub: solicitado remover; remoção remota depende de `gh` autenticado (não disponível neste ambiente).

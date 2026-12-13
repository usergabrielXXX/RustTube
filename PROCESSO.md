# RustTube — processo e decisões

Data: 2026-12-11

Este documento registra o escopo, as decisões e o plano do RustTube. Ele
substitui o `PROCESSO.md` antigo (cliente completo em C++/Qt), preservado em
[`docs/FULL-CLIENT.md`](docs/FULL-CLIENT.md).

## 1. Objetivo

Um player de YouTube **leve e Linux-first**, com tendências, busca, reprodução,
fila e histórico. O foco é consumir poucos recursos: nada de WebEngine, Electron
ou JavaScript do site rodando permanentemente.

## 2. Não objetivos (por agora)

- Clone completo da interface do YouTube.
- Login Google, comentários, curtidas e inscrições via OAuth.
- Suporte a Windows no curto prazo.
- Embutir libmpv dentro do processo do app; o embed atual usa mpv separado via
  janela filha X11 (`--wid`).
- Bloqueio de anúncios como recurso de produto (o `yt-dlp` extrai o stream
  direto; isso é consequência, não objetivo).

## 3. Decisões

| Tema | Decisão |
| --- | --- |
| Linguagem | Rust, edição 2021 |
| Interface | GTK4 + libadwaita via Relm4 0.11, Linux-first |
| Licença da UI | GTK4/libadwaita (LGPL) e Relm4 (MIT/Apache) |
| Busca/metadados | YouTube Data API v3 como fonte principal; `yt-dlp` como fallback |
| Chave da API | `~/.config/rusttube/config.json` com permissão `600`, ou `RUSTTUBE_YOUTUBE_API_KEY` |
| Chamadas da API | `curl` com a chave no cabeçalho `X-Goog-Api-Key`, passada pela entrada padrão |
| Reprodução | `mpv` em processo separado, **online por streaming** |
| Download | Só por comando explícito, em fase futura; nada é salvo por padrão |
| Controle do player | IPC JSON em socket Unix (`--input-ipc-server`); socket único por usuário para permitir comandos CLI (`pausar`, `tocar`) na mesma instância `mpv` |
| Opções do player | Engrenagem na barra: qualidade (`auto`/720/480/360/1080/best), velocidade (0,5x–2x), repetir, SponsorBlock, canal, fila, log e parar |
| Persistência | JSON com gravação atômica (`.tmp` + rename) e permissão `600`; `preferencias.json` tem campo `versao` |
| Sugestões de busca | Endpoint público `suggestqueries.google.com` (não é API oficial); falha é silenciosa e cai para `buscas.json` (máx. 10) |
| Erros | Busca/reprodução classificam anti-bot, 403, vídeo indisponível, rede e extração, mostrando dica acionável |
| Vídeo embutido | X11 `--wid` ativo; `--x11-bypass-compositor=no` evita o "buraco" do compositor; child oculto quando ocioso e fundo preto opaco (`0xFF000000` no visual RGBA). Sem embed X11 disponível, cai para janela externa do mpv. |
| Configuração | XDG (`~/.config/rusttube`, `~/.cache/rusttube`); `ytdlp_raw_options` opcional (cookies/anti-bot), validado. |
| Nomes | Funções, variáveis, tipos e comentários em português |
| Commits | Pequenos, por etapa concluída |
| Segredos | Fora do git; `config.json` ignorado e, de preferência, fora da árvore |

A chave **nunca** vai para URL, linha de comando, log ou commit. O diagnóstico
mostra apenas se ela existe. A variável de ambiente vence o arquivo.

## 4. Arquitetura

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
└────────────────────┘                       │   mpv    │──VA-API──> tela
                                             └──────────┘
```

Fluxo de busca e reprodução:

1. A interface pede tendências, categoria ou busca.
2. `fonte.rs` usa a API oficial quando há chave; se a chamada falhar (cota,
   rede ou chave), a busca cai para o `yt-dlp`. Tendências e categorias exigem
   a API.
3. Os cartões aparecem na hora, com placeholders; as miniaturas são baixadas
   em paralelo para `~/.cache/rusttube/miniaturas/` e a lista é redesenhada
   quando terminam (uma mensagem `MiniaturasProntas`).
4. Ao clicar em um cartão, o app inicia o `mpv` (uma vez) com um socket IPC e
   um embed X11 que nasce oculto, com fundo preto opaco.
5. O app envia `loadfile <url> replace`; o `mpv` resolve a URL com o próprio
   hook do `yt-dlp` e toca com VA-API. Enquanto a extração não termina, o
   child X11 continua oculto e a barra mostra "Carregando vídeo…".
6. O tempo até o primeiro quadro é dominado pelo `yt-dlp` (~5–6 s por vídeo);
   tendências/busca pela API costumam responder em menos de 1 s.

Por que não extrair a URL direta no app: URLs de stream expiram e exigem
cabeçalhos. Entregar a URL da página ao `mpv` deixa ele cuidar disso.

### Cota da API

A cota padrão é de **10.000 unidades por dia**:

| Chamada | Uso | Custo |
| --- | --- | --- |
| `videos.list` (`chart=mostPopular`) | tendências | 1 |
| `videos.list` (por IDs) | detalhes de até 50 vídeos | 1 |
| `videoCategories.list` | categorias dos chips | 1 |
| `channels.list` | dados de canal | 1 |
| `search.list` | busca por termo | 100 |

Uma busca pela interface custa até **101 unidades**. A cota é gasta apenas
quando a API responde; o fallback para `yt-dlp` não usa a chave.

## 5. Módulos

- `main.rs`: parsing do CLI e despacho de comandos.
- `comando.rs`: execução de processos externos, inclusive com entrada padrão.
- `configuracao.rs`: leitura da chave fora do repositório e caminhos XDG.
- `diagnostico.rs`: versões e verificação do ambiente.
- `embutido.rs`: janela filha X11 usada pelo `mpv --wid`; posicionamento,
  visibilidade idempotente e fundo preto opaco.
- `erro.rs`: tipo de erro do app, com mensagens em português.
- `fonte.rs`: escolha entre API e `yt-dlp`, tendências e miniaturas.
- `formato.rs`: duração, visualizações compactas e tempo relativo.
- `interface.rs`: janela Relm4/GTK4, busca, chips, cards e clique para tocar.
- `player.rs`: processo do mpv, socket IPC, controles e estado.
- `video.rs`: tipo comum `VideoResumo` das duas fontes.
- `youtube.rs`: cliente da YouTube Data API v3 e cache de miniaturas.
- `ytdlp.rs`: busca via `ytsearch` e interpretação do JSON.
- `gui/relm4/estilo.css`: tema escuro e layout da interface.

## 6. Fases

1. **Estrutura + documentação + diagnóstico** (concluída).
2. **Busca via yt-dlp** (concluída): `--flat-playlist -J`, parsing dos campos
   usados e comando `rusttube buscar <termo>`.
3. **Player mpv + IPC** (concluída): inicia o mpv uma vez, carrega a URL,
   pausa, retoma, seek, volume, status e encerramento.
4. **Interface GTK4/Relm4 + API oficial** (concluída): tendências reais,
   busca com fallback, chips de categoria, miniaturas em cache, datas
   relativas, selo de ao vivo, clique para tocar e atualização pelo menu.
   A janela já tem barra de controles e reflete eventos do mpv (posição,
   pausa, fim e falha).
5. **Player integrado** (concluído): vídeo embutido na janela em X11 via
   mpv `--wid`, com `--x11-bypass-compositor=no` para não abrir "buraco" no
   compositor; barra de controles fica junto do vídeo. Fallback para janela
   externa quando o embed falha. SponsorBlock automático via API (categorias
   padrão). Modo "assistindo" no estilo YouTube (vídeo à esquerda, coluna
   "A seguir" à direita); buscar durante o vídeo atualiza essa coluna e mantém
   a reprodução. Tela cheia é da janela GTK (F11/botão), não do mpv; `Esc`
   apenas sai da tela cheia. Janela com decoração normal
   (fechar/minimizar/maximizar) e abertura maximizada. Miniaturas baixam em
   segundo plano e atualizam os cartões sem bloquear a lista.
6. **Biblioteca**: fila, histórico, inscrições por RSS, configuração e cache.
7. **Opcional**: legendas, migração para libmpv/vaapi render API, mais
   categorias/configuração do SponsorBlock.

Cada fase termina com build limpo, teste manual e commit.

## 7. Metas e medição

- Medir **PSS** do app, do `mpv` e do `yt-dlp` (transitório), não RSS somado.
- Meta inicial: **app abaixo de 100 MB** e **total abaixo de 300 MB** em 720p.
- Comparar com a linha de base do `browser-c` (~630 MB PSS na home do YouTube).
- Medir CPU em 720p e 1080p com H.264/VA-API.

## 8. Riscos

- **yt-dlp desatualizado** quebra com frequência. O app detecta a falha e
  orienta a atualização. A versão do apt (2024.04.09) já está velha.
- **Cota da API**: 10.000 unidades/dia por padrão. Buscas custam 100 cada;
  quando a cota acaba, a busca cai para o `yt-dlp`.
- **Chave exposta**: restringir a chave à YouTube Data API v3 no Google Cloud,
  manter o arquivo com permissão `600` e nunca versioná-lo. Se ela vazar,
  revogar e criar outra.
- **Codecs**: a GPU Ivy Bridge acelera só H.264. VP9/AV1 caem em software;
  forçar `avc1` e limitar a 720p é o padrão seguro.
- **Demora no início**: cada vídeo exige uma extração do `yt-dlp` (~5–6 s
  típicos, com picos de rede). Não é a API nem as miniaturas. Um cache curto de
  URLs resolvidas pode reduzir replay/retomada no futuro.
- **Termos de uso**: extração de stream é uso pessoal; não é o caminho oficial.
- **mpv ausente**: o diagnóstico avisa; instalar é um pacote.
- **GTK4 + libadwaita** estão instalados (runtime) e os pacotes de
  desenvolvimento são `libgtk-4-dev` e `libadwaita-1-dev`.
- **Windows** exigiria MSYS2/GTK4 ou outra UI; o núcleo (yt-dlp + mpv) é
  portátil, então a troca não exigiria reescrever a lógica.

## 9. Empacotamento e atualização

- **Pacote:** `.deb` para Linux (binário + desktop entry + dependências).
  `scripts/empacotar.sh` gera `.deb` + `.sha256` e `.asc` quando
  `RUSTTUBE_GPG_KEY` está definido.
- **Sem instalação local:** o desenvolvimento/testes usam `cargo run`.
- **Atualização:** `rusttube atualizar` verifica a release mais recente no
  GitHub (redirect, sem API/rate limit), mostra versão/URLs e só instala com
  `--sim`. O instalador exige SHA-256, usa temp file único, verifica `.asc`/GPG
  quando disponível e suporta `RUSTTUBE_REQUIRE_SIGNATURE=1`. O menu "Buscar
  atualização" apenas verifica/avisa.

## 10. Regras do projeto

- Comentários, nomes de funções, variáveis e tipos em português.
- Commits pequenos e descritivos, uma etapa por vez.
- Erros sempre visíveis ao usuário, sem silenciar.
- Nada de segredo no git; chave, `config.json` e afins ficam fora.
- A chave não aparece em URL, `argv`, log ou mensagem de erro.
- Não introduzir WebEngine/Electron.
- Preferir o mínimo de dependências; justificar cada crate nova.

## 11. Pendências

- Expor/editar `ytdlp_raw_options` na UI com cuidado (cookies sensíveis).
- Cache curto de URLs resolvidas pelo `yt-dlp` para acelerar replay.
- Atualização automática do yt-dlp ou apenas aviso.
- SQLite/migração quando histórico/biblioteca crescer (hoje JSON é suficiente).
- Legendas e escolha de faixa de áudio na UI.

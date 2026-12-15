# Interface Relm4/GTK4

Interface do RustTube com **Relm4 0.11 + GTK4 + libadwaita**. Esta é a stack
definitiva do projeto.

## Como executar

Configure a chave da YouTube Data API v3 conforme o `README.md` (arquivo em
`~/.config/rusttube/config.json`, fora do repositório). Depois:

```sh
cargo run -- interface
```

A janela abre maximizada, com decoração normal e tema escuro.

## O que existe hoje

- Topo com marca, busca e menu.
- Tendências do Brasil na tela inicial, com filtro de categoria.
- Busca por texto; filtros de ordem/duração/ao vivo; paginação ("Carregar mais").
- Abertura de URL de vídeo (`watch`/`youtu.be`/`shorts`) e playlist (`list=`) pela busca.
- Abertura de canal por URL `/channel/UC...`.
- Modo "assistindo": vídeo à esquerda, detalhes/comentários abaixo e lista "A seguir"/resultados à direita.
- Ao rolar os comentários, o vídeo recolhe para cima; voltar ao topo ou usar o botão de olho na barra reexibe.
- Página de assistir: título, canal, views/data, likes (públicos), descrição (mostrar mais/menos) e comentários públicos (carregar mais).
- Player embutido em X11 (`mpv --wid`) com barra própria (pausa, voltar/avançar, seek, volume 0–130%, autoplay, SponsorBlock, tela cheia).
- Atalhos (fora de campos de texto): `K`/Espaço pausa, `J/L` ±10s, `←/→` pulo, `↑/↓` volume, `M` mudo, `F` tela cheia, `0/Home` início.
- Fallback para janela externa do mpv quando o embed X11 não está disponível.
- Tela cheia da janela (F11/botão); `Esc` sai da tela cheia.
- Histórico, inscrições RSS, preferências locais.
- Sugestões de busca no topo: histórico local (com remoção) e autocomplete do
  YouTube, com o termo digitado destacado; ↑/↓ navega, Enter aceita, Esc fecha
  e clique fora fecha.
- Opções do player na engrenagem: qualidade (automática/720p/480p/360p/1080p/melhor),
  velocidade (0,25x–2x), pulo (5/10/15/30s), repetir vídeo, SponsorBlock, abrir canal, próximo da fila,
  log do mpv e parar.
- Menu do avatar com histórico, inscrições (incluindo gerenciar feeds RSS),
  voltar à posição da lista, como atualizar, abrir configuração, atalhos, sobre e sair.
- Erros de busca/reprodução com dica acionável (anti-bot, 403, rede, extração).

## Notas técnicas

- O mpv roda em processo separado e é controlado por IPC.
- Miniaturas são baixadas em segundo plano para `~/.cache/rusttube/miniaturas/`.
- Se o YouTube bloquear o `yt-dlp` (anti-bot), configure `ytdlp_raw_options` no config local (cookies).

## Consumo (referência antiga)

Medição de 2026-12-11 (build release, 12 miniaturas): app ~95 MB PSS em repouso;
mpv ~149 MB tocando 720p H.264 VA-API. Os valores variam conforme sessão.

## Licença

Código sob [MIT](../../LICENSE) (cabeçalho SPDX nos `.rs`).

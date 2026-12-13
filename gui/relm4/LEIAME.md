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
- Tendências do Brasil na tela inicial.
- Busca por texto; filtros de ordem/duração/ao vivo; paginação ("Carregar mais").
- Abertura de URL de vídeo (`watch`/`youtu.be`/`shorts`) e playlist (`list=`) pela busca.
- Abertura de canal por URL `/channel/UC...`.
- Modo "assistindo": vídeo à esquerda, lista "A seguir"/resultados à direita.
- Player embutido em X11 (`mpv --wid`) com barra própria (pausa, seek, volume, autoplay, SponsorBlock, tela cheia).
- Fallback para janela externa do mpv quando o embed X11 não está disponível.
- Tela cheia da janela (F11/botão); `Esc` sai da tela cheia.
- Histórico, inscrições RSS, preferências locais.
- Sugestões de busca no topo: histórico local (com remoção) e autocomplete do
  YouTube; ↑/↓ navega, Enter aceita, Esc fecha e clique fora fecha.
- Opções do player na engrenagem: qualidade (automática/720p/480p/360p/1080p/melhor),
  velocidade (0,5x–2x), repetir vídeo, SponsorBlock, abrir canal, próximo da fila,
  log do mpv e parar.
- Menu de perfil com atualização, abrir configuração, voltar à posição da lista e sair.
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

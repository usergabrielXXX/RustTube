# Plano estacionado — cliente completo (histórico)

> Documento histórico/arquivado. Não descreve o estado atual do RustTube.

> **Este documento não é o escopo atual.** Ele registra o plano original do
> projeto, quando se chamava CppTube: cliente completo com Qt WebEngine,
> YouTube Data API v3 e OAuth. O RustTube atual prioriza leveza com yt-dlp +
> mpv, sem WebEngine e sem API oficial. Este plano fica aqui como referência
> para uma possível versão futura "completa".

## Resumo do README original

- C++ (padrão da linguagem a definir na época)
- Qt 6 (Widgets ou QML/Quick)
- CMake como sistema de build
- Testes: Qt Test ou Catch2
- Escopo: navegação/busca, reprodução, inscrições, playlists, histórico,
  cache local de metadados
- Plataformas: Linux e Windows

# CppTube (plano original)

Projeto pessoal: um app nativo em C++ para Windows e Linux com a mesma interface do YouTube (barra lateral, chips de categoria, grid de vídeos em tema escuro), login com a conta Google, comentários, curtidas, inscrições e o restante das funções que a API oficial permite.

Este README registra o escopo, as decisões e os limites definidos até agora. Nada deste projeto foi compilado ou testado.

## Plataformas e toolchain

- Alvos: Windows 11 (x64) e Linux.
- Linguagem: C++20.
- Build: CMake 3.21 ou mais novo.
- Compiladores: MSVC no Windows; GCC ou Clang no Linux.
- Qt: 6.5 ou mais novo, instalado pelo instalador oficial. O Qt dos repositórios apt de Ubuntu e derivados costuma ser 6.2 ou 6.4, antigo demais.

## Decisões de arquitetura

| Camada | Escolha |
|---|---|
| UI | Qt 6 com QML (Qt Quick Controls, estilo Basic, tema escuro próprio) |
| Rede | `QNetworkAccessManager` falando com a YouTube Data API v3 (REST) |
| Login | OAuth 2.0 para app desktop: PKCE (S256), redirect em loopback `http://127.0.0.1:<porta>`, abrindo o navegador do sistema |
| Player | Qt WebEngine carregando o IFrame Player oficial do YouTube |
| Cache | Disco para miniaturas, SQLite para metadados e respostas da API |

O login **não** pode ser feito dentro de uma webview embutida, porque o Google bloqueia esse fluxo. Por isso o navegador do sistema e o servidor loopback.

## Limites da API que moldam o projeto

1. **Reprodução.** A API não entrega o vídeo. O caminho permitido pelos termos do YouTube é o IFrame Player em uma view web embutida. Extrair streams por conta própria (yt-dlp, InnerTube) viola os termos e quebra com frequência; esse caminho está fora do projeto.
2. **Página inicial.** O feed personalizado da home não existe na API. O CppTube aproxima com vídeos novos das inscrições, mais populares da região (`videos.list` com `chart=mostPopular`) e buscas baseadas em interesses. Fica parecido, não idêntico.
3. **Cota.** O padrão é 10.000 unidades por dia. Uma busca (`search.list`) custa 100 unidades; escritas (comentar, curtir) também custam mais que leituras. Conferir os custos na documentação oficial de cota. Cache de respostas e miniaturas é obrigatório.

Suporte da API:

| Recurso | Suportado |
|---|---|
| Login com a conta | Sim |
| Busca, detalhes de vídeo e canal | Sim |
| Ler comentários e respostas | Sim |
| Comentar e responder | Sim |
| Curtir e descurtir | Sim |
| Inscrições e playlists | Sim |
| Feed da home como no YouTube | Não |
| Histórico de exibição | Não |
| Shorts como feed | Não |
| Streams de vídeo para tocar | Não |

## Configuração do Google Cloud

1. Criar um projeto no Google Cloud Console e ativar a **YouTube Data API v3**.
2. Configurar a tela de consentimento OAuth.
3. Criar um client ID do tipo **Desktop app**. O endpoint de token do Google exige `client_secret` mesmo com PKCE.
4. Opcional: criar uma API key, para o feed carregar antes do login.
5. Escopo usado: `https://www.googleapis.com/auth/youtube.force-ssl`, que cobre leitura, comentar, curtir e inscrever-se.
6. Em modo "Testing", pelo que sei o refresh token expira em 7 dias. Para uso pessoal, publicar o app em produção sem verificação evita isso, ao custo de um aviso de app não verificado no login.

Nenhum desses valores existe no repositório. Eles ficam em `config.json`, que não vai para o git.

```json
{
  "client_id": "SEU_CLIENT_ID.apps.googleusercontent.com",
  "client_secret": "SEU_CLIENT_SECRET",
  "api_key": "",
  "region_code": "BR"
}
```

Ordem de busca do `config.json`: variável `CPPTUBE_CONFIG`, diretório atual, diretório de configuração do app.

## Módulos planejados

- `Config`: leitura do `config.json`.
- `OAuthClient`: fluxo PKCE com servidor loopback, troca de código por token, renovação por refresh token, logout com revogação. O refresh token fica em `QSettings` na primeira versão e deve migrar para armazenamento seguro do sistema (por exemplo QtKeychain).
- `YouTubeApi`: GET genérico na API v3 usando o token OAuth, ou a `api_key` quando não há sessão; informações da conta logada (nome e avatar).
- `VideoModel`: modelo de lista para o grid, com paginação por `pageToken`, filtro por categoria, formatação de duração (ISO 8601), visualizações e tempo relativo em pt-BR, e avatar do canal via `channels.list`.
- QML: janela principal, barra lateral, barra de chips, card de vídeo, imagem com cantos arredondados.

## Interface

Réplica do estilo do YouTube: cabeçalho com logo, campo de pesquisa centralizado e botão de login ou avatar; barra lateral com Início, Shorts, Inscrições e Você; chips de categoria; grid de cards com miniatura 16:9, duração, avatar do canal, título em até 2 linhas, canal, visualizações e tempo.

Os chips do YouTube real são personalizados. Aqui eles mapeiam para categorias do `mostPopular` (Música, Jogos, Notícias, Ciência e tecnologia, Esportes, Entretenimento, Comédia, Educação). Algumas categorias podem não ter chart em certas regiões e devolver erro, que deve aparecer na interface.

## Roadmap

1. Janela principal, login OAuth e feed de populares com paginação.
2. Busca (`search.list`, 100 unidades por chamada) e página de resultados.
3. Player com Qt WebEngine (IFrame Player) e tela do vídeo.
4. Comentários: ler, comentar e responder.
5. Curtir e descurtir, inscrever-se, playlists.
6. Feed de inscrições como aproximação da home.
7. Cache de miniaturas em disco e de metadados em SQLite; tratamento de cota esgotada.
8. Ícones SVG no lugar dos glifos provisórios; armazenamento seguro do refresh token.

## Regras do projeto

- Não extrair nem reproduzir streams fora do IFrame Player oficial.
- Não embutir client ID, secret ou API key no código nem no git.
- Tratar a cota como recurso escasso: cachear, paginar sob demanda e evitar `search.list` desnecessário.
- Mostrar erros da API ao usuário na interface, sem silenciar.

## Build

Linux (substitua `6.x.x` pela versão instalada):

```
sudo apt install build-essential cmake ninja-build libgl1-mesa-dev libxkbcommon-dev
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH=$HOME/Qt/6.x.x/gcc_64
cmake --build build
cp config.example.json config.json
./build/cpptube
```

Windows 11, no "x64 Native Tools Command Prompt for VS 2022":

```
cmake -S . -B build -G "Visual Studio 17 2022" -A x64 -DCMAKE_PREFIX_PATH=C:/Qt/6.x.x/msvc2022_64
cmake --build build --config Release
C:\Qt\6.x.x\msvc2022_64\bin\windeployqt.exe build\Release\cpptube.exe
copy config.example.json build\Release\config.json
build\Release\cpptube.exe
```

## Status

- Código: não compilado nem testado.
- Pendente de você: `client_id`, `client_secret` e, se quiser, `api_key` do Google Cloud Console.
- Primeiro a verificar quando houver código: o `find_package` do Qt 6.5, o carregamento de `QtQuick.Effects` e o fluxo de login completo.


---

Licença atual do projeto RustTube: [MIT](../LICENSE).

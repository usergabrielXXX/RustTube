// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::video::VideoResumo;
use crate::{comando, erro::Erro};

/// Quantidade padrão de resultados devolvidos por busca.
pub const LIMITE_PADRAO: usize = 10;

/// Versão date-based mínima recomendada do yt-dlp.
///
/// O YouTube muda com frequência; versões antigas costumam falhar na
/// extração. O diagnóstico apenas avisa, não bloqueia a reprodução.
pub const VERSAO_MINIMA_RECOMENDADA: &str = "2025.06.01";

/// Devolve a versão do yt-dlp instalado.
pub fn versao() -> Result<String, Erro> {
    Ok(comando::capturar("yt-dlp", &["--version"])?
        .trim()
        .to_string())
}

/// Classifica uma mensagem de erro do yt-dlp/mpv e devolve uma dica curta.
///
/// A ideia é transformar erros técnicos (403, anti-bot, extração) em uma
/// orientação acionável, mantendo o erro original visível na interface.
pub fn dica_para_texto(texto: &str) -> Option<&'static str> {
    let minusculo = texto.to_lowercase();
    let contem = |padroes: &[&str]| padroes.iter().any(|padrao| minusculo.contains(padrao));

    if contem(&[
        "programa não encontrado: yt-dlp",
        "programa nao encontrado: yt-dlp",
    ]) {
        return Some("Dica: instale o yt-dlp para a busca e a reprodução funcionarem.");
    }

    if contem(&[
        "programa não encontrado: mpv",
        "programa nao encontrado: mpv",
    ]) {
        return Some("Dica: instale o mpv para reproduzir os vídeos.");
    }

    if contem(&[
        "programa não encontrado: gpg",
        "programa nao encontrado: gpg",
    ]) {
        return Some("Dica: instale o gnupg para verificar a assinatura das atualizações.");
    }

    if contem(&[
        "sign in to confirm",
        "not a bot",
        "confirm you're not a bot",
        "confirm you’re not a bot",
        "cookies",
    ]) {
        return Some(
            "Dica: o YouTube pediu verificação anti-bot; atualize o yt-dlp e configure cookies em ytdlp_raw_options (ex.: cookies-from-browser=firefox).",
        );
    }

    if contem(&["http error 403", "403: forbidden", "403 forbidden"]) {
        return Some(
            "Dica: o YouTube negou o stream (403); tente abrir de novo, atualize o yt-dlp ou configure cookies.",
        );
    }

    if contem(&["http error 429", "too many requests", "rate limit"]) {
        return Some(
            "Dica: muitas requisições ao YouTube; aguarde alguns minutos ou configure cookies.",
        );
    }

    if contem(&[
        "private video",
        "video unavailable",
        "this video is not available",
        "removed by the uploader",
        "does not exist",
        "conteúdo indisponível",
    ]) {
        return Some("Dica: o vídeo parece privado, removido ou bloqueado na sua região.");
    }

    if contem(&[
        "unable to extract",
        "no video formats",
        "requested format is not available",
        "unsupported url",
        "failed to extract",
    ]) {
        return Some("Dica: falha de extração; atualize o yt-dlp e tente novamente.");
    }

    if contem(&[
        "timed out",
        "timeout",
        "temporary failure",
        "name or service not known",
        "getaddrinfo",
        "connection refused",
        "network is unreachable",
        "ssl",
    ]) {
        return Some("Dica: verifique a conexão com a internet e tente novamente.");
    }

    None
}

/// Aplica `dica_para_texto` à mensagem de um erro do aplicativo.
pub fn dica_para_erro(erro: &Erro) -> Option<&'static str> {
    dica_para_texto(&erro.to_string())
}

/// Indica falha transitória de início (403/sem dados), candidata a retry automático.
///
/// É conservador: só retorna `true` para padrões típicos de URL/stream recusado
/// ou reprodução sem dados. Bloqueios explícitos (anti-bot/login/privado) não
/// entram aqui.
pub fn falha_transitoria_inicio(texto: &str) -> bool {
    let minusculo = texto.to_lowercase();
    let contem = |padroes: &[&str]| padroes.iter().any(|padrao| minusculo.contains(padrao));

    if contem(&[
        "sign in to confirm",
        "not a bot",
        "confirm you're not a bot",
        "confirm you’re not a bot",
        "private video",
        "video unavailable",
        "this video is not available",
        "members-only",
        "member only",
        "age-restricted",
    ]) {
        return false;
    }

    contem(&[
        "no audio or video data played",
        "no video or audio streams selected",
        "failed to recognize file format",
        "mpv não obteve stream válido",
        "acesso/stream negado pelo youtube (http 403)",
        "http error 403",
        "403: forbidden",
        "403 forbidden",
    ])
}

/// Avisa quando a versão do yt-dlp parece antiga para o YouTube atual.
pub fn avaliar_versao(versao: &str) -> Option<String> {
    fn partes(texto: &str) -> Option<Vec<u32>> {
        let texto = texto.trim();
        if texto.is_empty() {
            return None;
        }
        texto
            .split('.')
            .map(|parte| parte.parse::<u32>().ok())
            .collect()
    }

    let atual = partes(versao)?;
    let minima = partes(VERSAO_MINIMA_RECOMENDADA)?;

    let mut desatualizada = false;
    for indice in 0..atual.len().max(minima.len()) {
        let valor_atual = *atual.get(indice).unwrap_or(&0);
        let valor_minimo = *minima.get(indice).unwrap_or(&0);
        if valor_atual < valor_minimo {
            desatualizada = true;
            break;
        }
        if valor_atual > valor_minimo {
            break;
        }
    }

    desatualizada.then(|| {
        format!(
            "versão {versao} pode estar desatualizada (recomendado ≥ {VERSAO_MINIMA_RECOMENDADA})"
        )
    })
}

/// Busca vídeos no YouTube usando `ytsearch` do yt-dlp.
///
/// Usa `--flat-playlist` para não resolver cada vídeo, o que torna a busca
/// rápida e evita baixar qualquer mídia.
pub fn buscar(termo: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    let termo = termo.trim();
    let limite = limite.max(1);
    let expressao = format!("ytsearch{limite}:{termo}");

    let saida = comando::capturar(
        "yt-dlp",
        &[
            "--flat-playlist",
            "--no-warnings",
            "-J",
            "--",
            expressao.as_str(),
        ],
    )?;

    interpretar_busca(&saida)
}

/// Converte o JSON do yt-dlp em uma lista de `VideoResumo`.
///
/// Entradas incompletas ou estranhas são ignoradas em vez de derrubar a busca
/// inteira. O JSON de topo precisa ser o de uma playlist (`--flat-playlist`).
pub fn interpretar_busca(saida: &str) -> Result<Vec<VideoResumo>, Erro> {
    let raiz: Value = serde_json::from_str(saida).map_err(|fonte| Erro::RespostaInvalida {
        programa: "yt-dlp".to_string(),
        motivo: format!("JSON inválido: {fonte}"),
    })?;

    let Some(entradas) = raiz.get("entries") else {
        return Err(Erro::RespostaInvalida {
            programa: "yt-dlp".to_string(),
            motivo: "campo \"entries\" ausente".to_string(),
        });
    };

    let entradas = entradas.as_array().cloned().unwrap_or_default();
    let mut videos = Vec::with_capacity(entradas.len());

    for entrada in &entradas {
        if let Some(video) = interpretar_entrada(entrada) {
            videos.push(video);
        }
    }

    Ok(videos)
}

fn interpretar_entrada(entrada: &Value) -> Option<VideoResumo> {
    let id = texto(entrada, "id")?;
    let titulo = texto(entrada, "title").or_else(|| texto(entrada, "fulltitle"))?;

    let url = texto(entrada, "webpage_url")
        .or_else(|| texto(entrada, "url"))
        .map(|url| {
            if url.starts_with("http") {
                url
            } else {
                format!("https://www.youtube.com/watch?v={url}")
            }
        })
        .unwrap_or_else(|| format!("https://www.youtube.com/watch?v={id}"));

    Some(VideoResumo {
        id,
        titulo,
        canal: texto(entrada, "channel").or_else(|| texto(entrada, "uploader")),
        canal_id: texto(entrada, "channel_id"),
        duracao_segundos: entrada
            .get("duration")
            .and_then(Value::as_f64)
            .filter(|duracao| duracao.is_finite() && *duracao >= 0.0)
            .map(|duracao| duracao.round() as u64),
        visualizacoes: entrada.get("view_count").and_then(Value::as_u64),
        publicado_em: None,
        ao_vivo: entrada.get("live_status").and_then(Value::as_str) == Some("is_live"),
        url,
        miniatura: escolher_miniatura(entrada),
        descricao: texto(entrada, "description"),
        curtidas: entrada.get("like_count").and_then(Value::as_u64),
        contagem_comentarios: entrada.get("comment_count").and_then(Value::as_u64),
        legendas: entrada
            .get("subtitles")
            .and_then(Value::as_object)
            .map(|mapa| !mapa.is_empty())
            .unwrap_or(false),
        hd: entrada
            .get("height")
            .and_then(Value::as_u64)
            .map(|altura| altura >= 720)
            .unwrap_or(false),
        incorporavel: None,
        espectadores_ao_vivo: entrada.get("concurrent_view_count").and_then(Value::as_u64),
        restricao_regional: None,
        idioma: texto(entrada, "language"),
        licenca: texto(entrada, "license"),
        categoria_id: None,
        conteudo_sintetico: None,
    })
}

fn texto(valor: &Value, chave: &str) -> Option<String> {
    valor
        .get(chave)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(str::to_string)
}

/// Escolhe a miniatura com largura mais próxima de 320 px, que é suficiente
/// para listas e evita baixar imagens grandes.
fn escolher_miniatura(entrada: &Value) -> Option<String> {
    let lista = entrada.get("thumbnails")?.as_array()?;
    let mut escolhida: Option<(u64, String)> = None;

    for miniatura in lista {
        let Some(url) = miniatura.get("url").and_then(Value::as_str) else {
            continue;
        };
        let largura = miniatura.get("width").and_then(Value::as_u64).unwrap_or(0);
        let distancia = largura.abs_diff(320);

        if escolhida
            .as_ref()
            .is_none_or(|(melhor_distancia, _)| distancia < *melhor_distancia)
        {
            escolhida = Some((distancia, url.to_string()));
        }
    }

    escolhida.map(|(_, url)| url)
}

/// Faixa de legenda disponível no vídeo (manual ou automática).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegendaIdioma {
    pub codigo: String,
    pub nome: String,
    pub automatica: bool,
}

impl LegendaIdioma {
    /// Rótulo amigável exibido no menu/diálogo de legendas.
    pub fn rotulo(&self) -> String {
        if self.automatica {
            format!("{} (automática)", self.nome)
        } else {
            self.nome.clone()
        }
    }
}

/// Resultado do download de legendas para o vídeo atual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoLegendas {
    pub arquivos: Vec<PathBuf>,
    pub rotulo: String,
}

/// Diretório de cache das legendas baixadas.
pub fn caminho_legendas() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|diretorio| !diretorio.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|diretorio| !diretorio.trim().is_empty())
                .map(|diretorio| PathBuf::from(diretorio).join(".cache"))
        })
        .unwrap_or_else(std::env::temp_dir);

    base.join("rusttube").join("legendas")
}

/// Normaliza o modo de download escolhido na interface.
pub fn normalizar_modo_download(modo: &str) -> &'static str {
    if modo.trim().eq_ignore_ascii_case("audio") {
        "audio"
    } else {
        "video"
    }
}

/// Normaliza a qualidade de vídeo do download (`best`, `1080`, `720`, `480`, `360`).
pub fn normalizar_qualidade_download(qualidade: &str) -> &'static str {
    match qualidade.trim() {
        "best" => "best",
        "1080" => "1080",
        "720" => "720",
        "480" => "480",
        "360" => "360",
        _ => "720",
    }
}

/// Monta os argumentos do `yt-dlp` para o download pela interface.
///
/// Inclui sempre `--` antes da URL para impedir que ela seja interpretada
/// como opção, e grava em `destino` usando `%(title)s [%(id)s].%(ext)s`.
pub fn argumentos_download(url: &str, modo: &str, qualidade: &str, destino: &Path) -> Vec<String> {
    let mut args = vec!["--newline".to_string(), "--progress".to_string()];

    if normalizar_modo_download(modo) == "audio" {
        args.extend([
            "-f".to_string(),
            "bestaudio/best".to_string(),
            "-x".to_string(),
            "--audio-format".to_string(),
            "mp3".to_string(),
        ]);
    } else {
        let formato = match normalizar_qualidade_download(qualidade) {
            "best" => "bestvideo*+bestaudio/best".to_string(),
            altura => format!(
                "bv*[height<={altura}][vcodec^=avc1]+ba/b[height<={altura}][vcodec^=avc1]/bv*[height<={altura}]+ba/b[height<={altura}]/best"
            ),
        };
        args.extend(["-f".to_string(), formato]);
    }

    let saida = destino.join("%(title)s [%(id)s].%(ext)s");
    args.push("-o".to_string());
    args.push(saida.to_string_lossy().to_string());
    args.push("--".to_string());
    args.push(url.to_string());
    args
}

/// Interpreta uma linha de saída do `yt-dlp --newline --progress`.
///
/// Devolve `Some((texto, progresso))` apenas para linhas relevantes
/// (`[download]`, `Destination` ou com percentual). `progresso` é `-1.0`
/// quando a linha não traz percentual; `texto` é truncado em 180 caracteres.
pub fn interpretar_linha_progresso_download(linha: &str) -> Option<(String, f64)> {
    let texto = linha.trim();
    if texto.is_empty() {
        return None;
    }

    let mut progresso = -1.0;
    if let Some(pos) = texto.find('%') {
        let antes = &texto[..pos];
        let numero: String = antes
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        let numero = numero.replace(',', ".");
        if let Ok(valor) = numero.parse::<f64>() {
            progresso = valor.clamp(0.0, 100.0);
        }
    }

    if texto.contains("[download]") || texto.contains("Destination") || progresso >= 0.0 {
        Some((texto.chars().take(180).collect(), progresso))
    } else {
        None
    }
}

/// Lista as faixas de legenda (manuais e automáticas) disponíveis no vídeo.
///
/// Usa `yt-dlp --list-subs` e interpreta a saída textual; é a forma mais
/// estável de descobrir também os idiomas traduzidos automaticamente.
pub fn listar_legendas(url: &str) -> Result<Vec<LegendaIdioma>, Erro> {
    let mut args: Vec<String> = vec![
        "--no-warnings".to_string(),
        "--skip-download".to_string(),
        "--list-subs".to_string(),
    ];
    args.extend(crate::configuracao::ytdlp_argumentos_extras());
    args.push("--".to_string());
    args.push(url.to_string());

    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let saida = comando::capturar("yt-dlp", &refs)?;
    Ok(interpretar_lista_legendas(&saida))
}

/// Interpreta a saída de `yt-dlp --list-subs`.
pub fn interpretar_lista_legendas(saida: &str) -> Vec<LegendaIdioma> {
    let mut manuais: Vec<LegendaIdioma> = Vec::new();
    let mut automaticas: Vec<LegendaIdioma> = Vec::new();
    let mut secao: Option<bool> = None;

    for linha in saida.lines() {
        let texto = linha.trim();
        if texto.contains("Available subtitles for") {
            secao = Some(false);
            continue;
        }
        if texto.contains("Available automatic captions for") {
            secao = Some(true);
            continue;
        }
        if texto.is_empty() || texto.starts_with('[') || texto.starts_with("Language") {
            continue;
        }
        let Some(eh_automatica) = secao else {
            continue;
        };

        let palavras: Vec<&str> = texto.split_whitespace().collect();
        let Some(codigo) = palavras.first().copied() else {
            continue;
        };
        if codigo.is_empty() || codigo.contains(char::is_whitespace) {
            continue;
        }

        // A última coluna traz os formatos separados por vírgula; o alinhamento
        // do yt-dlp pode usar só um espaço entre o nome e os formatos.
        let mut fim = palavras.len();
        while fim > 1 {
            let token = palavras[fim - 1];
            let formatos_validos = token
                .split(',')
                .map(str::trim)
                .filter(|formato| !formato.is_empty())
                .all(eh_formato)
                && token.split(',').any(|formato| !formato.trim().is_empty());
            if !formatos_validos {
                break;
            }
            fim -= 1;
        }

        let mut nome = palavras[1..fim].join(" ");
        if nome.is_empty() {
            nome = nome_idioma_padrao(codigo);
        }

        let item = LegendaIdioma {
            codigo: codigo.to_string(),
            nome,
            automatica: eh_automatica,
        };
        if eh_automatica {
            automaticas.push(item);
        } else {
            manuais.push(item);
        }
    }

    // Faixa manual tem prioridade sobre a automática do mesmo idioma.
    let codigos_manuais: Vec<String> = manuais.iter().map(|l| l.codigo.clone()).collect();
    automaticas.retain(|l| !codigos_manuais.contains(&l.codigo));

    manuais.sort_by_key(|a| a.nome.to_lowercase());
    automaticas.sort_by(|a, b| {
        let prioridade = |l: &LegendaIdioma| -> u8 {
            if l.codigo.starts_with("pt") {
                0
            } else if !l.codigo.contains('-') {
                1
            } else {
                2
            }
        };
        (
            prioridade(a),
            a.nome.to_lowercase(),
            a.codigo.to_lowercase(),
        )
            .cmp(&(
                prioridade(b),
                b.nome.to_lowercase(),
                b.codigo.to_lowercase(),
            ))
    });

    manuais.append(&mut automaticas);
    manuais
}

fn eh_formato(formato: &str) -> bool {
    matches!(
        formato,
        "vtt" | "srt" | "ttml" | "srv1" | "srv2" | "srv3" | "json3" | "ass" | "lrc" | "mp4"
    )
}

/// Nome amigável para códigos de idioma quando o yt-dlp não informa um.
pub fn nome_idioma_padrao(codigo: &str) -> String {
    match codigo {
        "pt-BR" => return "Português (Brasil)".to_string(),
        "pt-PT" => return "Português (Portugal)".to_string(),
        _ => {}
    }
    let base = codigo.split('-').next().unwrap_or(codigo);
    let nome = match base {
        "pt" => "Português",
        "en" => "Inglês",
        "es" => "Espanhol",
        "fr" => "Francês",
        "de" => "Alemão",
        "it" => "Italiano",
        "ja" => "Japonês",
        "ko" => "Coreano",
        "zh" => "Chinês",
        "ru" => "Russo",
        "ar" => "Árabe",
        "hi" => "Hindi",
        "id" => "Indonésio",
        "tr" => "Turco",
        "nl" => "Holandês",
        "pl" => "Polonês",
        "sv" => "Sueco",
        "uk" => "Ucraniano",
        "vi" => "Vietnamita",
        "th" => "Tailandês",
        "fa" => "Persa",
        "he" => "Hebraico",
        "ro" => "Romeno",
        "el" => "Grego",
        "cs" => "Tcheco",
        "hu" => "Húngaro",
        "fi" => "Finlandês",
        "da" => "Dinamarquês",
        "no" => "Norueguês",
        "bn" => "Bengali",
        "ta" => "Tâmil",
        "te" => "Telugo",
        "mr" => "Marati",
        "ur" => "Urdu",
        "ms" => "Malaio",
        "fil" => "Filipino",
        _ => return codigo.to_uppercase(),
    };
    nome.to_string()
}

/// Escolhe a melhor faixa padrão: prefere português (manual, depois
/// automática), depois inglês, depois a primeira faixa manual ou automática.
pub fn escolher_idioma_padrao(legendas: &[LegendaIdioma]) -> Option<String> {
    for alvo in ["pt-BR", "pt-PT", "pt"] {
        if let Some(l) = legendas.iter().find(|l| !l.automatica && l.codigo == alvo) {
            return Some(l.codigo.clone());
        }
    }
    if let Some(l) = legendas
        .iter()
        .find(|l| !l.automatica && l.codigo.starts_with("pt"))
    {
        return Some(l.codigo.clone());
    }
    for alvo in ["pt-BR", "pt-PT", "pt"] {
        if let Some(l) = legendas.iter().find(|l| l.automatica && l.codigo == alvo) {
            return Some(l.codigo.clone());
        }
    }
    if let Some(l) = legendas
        .iter()
        .find(|l| l.automatica && l.codigo.starts_with("pt"))
    {
        return Some(l.codigo.clone());
    }
    if let Some(l) = legendas
        .iter()
        .find(|l| l.codigo == "en" || l.codigo.starts_with("en-"))
    {
        return Some(l.codigo.clone());
    }
    legendas
        .iter()
        .find(|l| !l.automatica)
        .or_else(|| legendas.first())
        .map(|l| l.codigo.clone())
}

fn id_seguro(url: &str) -> String {
    let bruto = if let Some(v) = url
        .split("v=")
        .nth(1)
        .and_then(|resto| resto.split('&').next())
    {
        v.to_string()
    } else if let Some(resto) = url.strip_prefix("https://youtu.be/") {
        resto
            .split(['?', '&', '/'])
            .next()
            .unwrap_or(resto)
            .to_string()
    } else {
        url.to_string()
    };

    let mut seguro: String = bruto
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    if seguro.is_empty() {
        seguro = "video".to_string();
    }
    seguro
}

/// Baixa as legendas do idioma informado para o cache e devolve os arquivos.
pub fn baixar_legendas(url: &str, idioma: &str) -> Result<Vec<PathBuf>, Erro> {
    let dir = caminho_legendas().join(id_seguro(url));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|fonte| Erro::Ambiente {
        descricao: format!("o diretório de legendas {}", dir.display()),
        fonte,
    })?;

    let modelo = dir.join("%(id)s.%(ext)s");
    let mut args: Vec<String> = vec![
        "--no-warnings".to_string(),
        "--skip-download".to_string(),
        "--write-subs".to_string(),
        "--write-auto-subs".to_string(),
        "--sub-langs".to_string(),
        idioma.to_string(),
        "--sub-format".to_string(),
        "vtt/srt/best".to_string(),
        "-o".to_string(),
        modelo.to_string_lossy().to_string(),
    ];
    args.extend(crate::configuracao::ytdlp_argumentos_extras());
    args.push("--".to_string());
    args.push(url.to_string());

    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    comando::capturar("yt-dlp", &refs)?;

    let mut arquivos: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|fonte| Erro::Ambiente {
            descricao: format!("o diretório de legendas {}", dir.display()),
            fonte,
        })?
        .filter_map(Result::ok)
        .map(|entrada| entrada.path())
        .filter(|caminho| {
            caminho
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| matches!(ext.to_lowercase().as_str(), "vtt" | "srt" | "ass" | "ssa"))
                .unwrap_or(false)
        })
        .collect();
    arquivos.sort();
    Ok(arquivos)
}

/// Prepara as legendas do vídeo: usa o idioma salvo ou escolhe um padrão.
pub fn preparar_legendas(url: &str, idioma: Option<&str>) -> Result<ResultadoLegendas, Erro> {
    if let Some(codigo) = idioma.map(str::trim).filter(|s| !s.is_empty()) {
        let arquivos = baixar_legendas(url, codigo)?;
        if !arquivos.is_empty() {
            return Ok(ResultadoLegendas {
                arquivos,
                rotulo: nome_idioma_padrao(codigo),
            });
        }
        // O idioma salvo pode não existir neste vídeo: cai no padrão abaixo.
    }

    let lista = listar_legendas(url)?;
    let Some(codigo) = escolher_idioma_padrao(&lista) else {
        return Ok(ResultadoLegendas {
            arquivos: Vec::new(),
            rotulo: String::new(),
        });
    };
    let rotulo = lista
        .iter()
        .find(|l| l.codigo == codigo)
        .map(LegendaIdioma::rotulo)
        .unwrap_or_else(|| nome_idioma_padrao(&codigo));
    let arquivos = baixar_legendas(url, &codigo)?;
    Ok(ResultadoLegendas { arquivos, rotulo })
}

#[cfg(test)]
mod testes {
    use super::*;

    const JSON_EXEMPLO: &str = r#"{
        "_type": "playlist",
        "entries": [
            {
                "id": "aqz-KE-bpKQ",
                "title": "Big Buck Bunny",
                "channel": "Blender",
                "duration": 634.601,
                "view_count": 23674965,
                "url": "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
                "thumbnails": [
                    {"url": "https://i.ytimg.com/vi/aqz-KE-bpKQ/default.jpg", "width": 120},
                    {"url": "https://i.ytimg.com/vi/aqz-KE-bpKQ/mqdefault.jpg", "width": 320},
                    {"url": "https://i.ytimg.com/vi/aqz-KE-bpKQ/maxresdefault.jpg", "width": 1280}
                ]
            },
            {
                "id": "sem-detalhes",
                "title": "Vídeo sem canal nem duração"
            },
            {
                "title": "Entrada inválida, sem id"
            }
        ]
    }"#;

    #[test]
    fn interpreta_campos_principais() {
        let videos = interpretar_busca(JSON_EXEMPLO).expect("JSON válido");

        assert_eq!(videos.len(), 2);

        let primeiro = &videos[0];
        assert_eq!(primeiro.id, "aqz-KE-bpKQ");
        assert_eq!(primeiro.titulo, "Big Buck Bunny");
        assert_eq!(primeiro.canal.as_deref(), Some("Blender"));
        assert_eq!(primeiro.duracao_segundos, Some(635));
        assert_eq!(primeiro.visualizacoes, Some(23_674_965));
        assert_eq!(primeiro.url, "https://www.youtube.com/watch?v=aqz-KE-bpKQ");
        assert_eq!(
            primeiro.miniatura.as_deref(),
            Some("https://i.ytimg.com/vi/aqz-KE-bpKQ/mqdefault.jpg")
        );
    }

    #[test]
    fn preenche_url_a_partir_do_id() {
        let videos = interpretar_busca(JSON_EXEMPLO).expect("JSON válido");
        let segundo = &videos[1];

        assert_eq!(segundo.url, "https://www.youtube.com/watch?v=sem-detalhes");
        assert_eq!(segundo.canal, None);
        assert_eq!(segundo.duracao_segundos, None);
    }

    #[test]
    fn rejeita_json_invalido() {
        let erro = interpretar_busca("isto não é json").expect_err("deveria falhar");
        assert!(matches!(erro, Erro::RespostaInvalida { .. }));
    }

    #[test]
    fn rejeita_json_sem_entries() {
        let erro = interpretar_busca(r#"{"_type":"video"}"#).expect_err("deveria falhar");
        assert!(matches!(erro, Erro::RespostaInvalida { .. }));
    }

    #[test]
    fn aceita_lista_vazia() {
        let videos = interpretar_busca(r#"{"_type":"playlist","entries":[]}"#)
            .expect("playlist vazia é válida");
        assert!(videos.is_empty());
    }

    #[test]
    fn reconhece_dicas_de_erro() {
        assert!(dica_para_texto("ERROR: Sign in to confirm you're not a bot").is_some());
        assert!(dica_para_texto("HTTP Error 403: Forbidden").is_some());
        assert!(dica_para_texto("video unavailable").is_some());
        assert!(dica_para_texto("Unable to extract player response").is_some());
        assert!(dica_para_texto("temporary failure in name resolution").is_some());
        assert!(dica_para_texto("programa não encontrado: yt-dlp").is_some());
        assert!(dica_para_texto("erro qualquer sem classificação").is_none());
    }

    #[test]
    fn avalia_versao_do_yt_dlp() {
        assert!(avaliar_versao(VERSAO_MINIMA_RECOMENDADA).is_none());
        assert!(avaliar_versao("2026.12.01").is_none());
        assert!(avaliar_versao("2024.01.01").is_some());
        assert!(avaliar_versao("nightly").is_none());
    }

    const LISTA_LEGENDAS_EXEMPLO: &str = "\
[info] Available automatic captions for jNQXAC9IVRw:
Language    Name                               Formats
en                                             vtt
de                                             vtt
pt-en       Portuguese from English            vtt, srt, ttml
[info] Available subtitles for jNQXAC9IVRw:
Language    Name                               Formats
en          English                            vtt, srt
de          German                             vtt
";

    #[test]
    fn interpreta_lista_de_legendas() {
        let lista = interpretar_lista_legendas(LISTA_LEGENDAS_EXEMPLO);
        let codigos: Vec<&str> = lista.iter().map(|l| l.codigo.as_str()).collect();
        assert_eq!(codigos, vec!["en", "de", "pt-en"]);

        // Manual tem prioridade e é ordenada por nome; traduções automáticas
        // vêm depois, com português primeiro.
        assert!(!lista[0].automatica);
        assert_eq!(lista[0].nome, "English");
        assert!(!lista[1].automatica);
        assert_eq!(lista[1].nome, "German");
        assert!(lista[2].automatica);
        assert_eq!(lista[2].nome, "Portuguese from English");
        assert_eq!(lista[2].rotulo(), "Portuguese from English (automática)");
    }

    #[test]
    fn interpreta_legendas_manuais_com_um_espaco() {
        let saida = "\
[info] Available subtitles for 3nLsQ3cWthU:
Language Name                Formats
pt-BR    Portuguese (Brazil) vtt, srt, ttml, srv3, srv2, srv1, json3
en       English             vtt
";
        let lista = interpretar_lista_legendas(saida);
        assert_eq!(lista.len(), 2);
        assert_eq!(lista[0].codigo, "en");
        assert_eq!(lista[0].nome, "English");
        assert_eq!(lista[1].codigo, "pt-BR");
        assert_eq!(lista[1].nome, "Portuguese (Brazil)");
        assert!(!lista[1].automatica);
    }

    #[test]
    fn interpreta_legendas_automaticas_sem_nome() {
        let saida = "\
[info] Available automatic captions for abc:
Language  Name  Formats
en              vtt
pt-en           vtt
fr-en           vtt
";
        let lista = interpretar_lista_legendas(saida);
        let codigos: Vec<&str> = lista.iter().map(|l| l.codigo.as_str()).collect();
        assert_eq!(codigos, vec!["pt-en", "en", "fr-en"]);
        assert_eq!(lista[0].nome, "Português");
        assert_eq!(lista[1].nome, "Inglês");
        assert_eq!(lista[2].nome, "Francês");
    }

    #[test]
    fn escolhe_idioma_padrao_para_legendas() {
        let faixa = |codigo: &str, automatica: bool| LegendaIdioma {
            codigo: codigo.to_string(),
            nome: codigo.to_string(),
            automatica,
        };

        assert_eq!(escolher_idioma_padrao(&[]), None);
        assert_eq!(
            escolher_idioma_padrao(&[faixa("en", false), faixa("pt-BR", true)]),
            Some("pt-BR".to_string()),
            "português automático vence inglês"
        );
        assert_eq!(
            escolher_idioma_padrao(&[faixa("pt-en", true), faixa("pt", false)]),
            Some("pt".to_string()),
            "português manual vence automático"
        );
        assert_eq!(
            escolher_idioma_padrao(&[faixa("fr", false), faixa("en", false)]),
            Some("en".to_string()),
            "inglês é preferido quando não há português"
        );
        assert_eq!(
            escolher_idioma_padrao(&[faixa("fr", true), faixa("de", false)]),
            Some("de".to_string()),
            "fallback prefere a primeira faixa manual"
        );
    }

    #[test]
    fn nome_de_idioma_padrao() {
        assert_eq!(nome_idioma_padrao("pt-BR"), "Português (Brasil)");
        assert_eq!(nome_idioma_padrao("pt-PT"), "Português (Portugal)");
        assert_eq!(nome_idioma_padrao("en"), "Inglês");
        assert_eq!(nome_idioma_padrao("pt-en"), "Português");
        assert_eq!(nome_idioma_padrao("xx"), "XX");
    }

    #[test]
    fn gera_id_seguro_para_cache() {
        assert_eq!(
            id_seguro("https://www.youtube.com/watch?v=jNQXAC9IVRw"),
            "jNQXAC9IVRw"
        );
        assert_eq!(id_seguro("https://youtu.be/abc_123?t=10"), "abc_123");
        assert_eq!(id_seguro("https://www.youtube.com/watch?v=a/b c"), "a_b_c");
    }

    #[test]
    fn monta_argumentos_de_download_de_video() {
        let destino = std::path::Path::new("/tmp/downloads");
        let args = argumentos_download(
            "https://www.youtube.com/watch?v=abc",
            "video",
            "1080",
            destino,
        );

        assert_eq!(args[0], "--newline");
        assert_eq!(args[1], "--progress");
        let pos_f = args.iter().position(|a| a == "-f").expect("deve ter -f");
        assert!(args[pos_f + 1].contains("height<=1080"));
        let pos_o = args.iter().position(|a| a == "-o").expect("deve ter -o");
        assert_eq!(args[pos_o + 1], "/tmp/downloads/%(title)s [%(id)s].%(ext)s");
        let pos_sep = args.iter().position(|a| a == "--").expect("deve ter --");
        assert_eq!(pos_sep + 1, args.len() - 1);
        assert_eq!(args[pos_sep + 1], "https://www.youtube.com/watch?v=abc");
    }

    #[test]
    fn monta_argumentos_de_download_de_audio() {
        let destino = std::path::Path::new("/tmp/audio");
        let args = argumentos_download("https://youtu.be/abc", "audio", "1080", destino);

        let pos_f = args.iter().position(|a| a == "-f").expect("deve ter -f");
        assert_eq!(args[pos_f + 1], "bestaudio/best");
        assert!(args.iter().any(|a| a == "-x"));
        let pos_audio = args
            .iter()
            .position(|a| a == "--audio-format")
            .expect("deve ter --audio-format");
        assert_eq!(args[pos_audio + 1], "mp3");
        assert!(args.iter().all(|a| !a.contains("height<=")));
        assert_eq!(args[args.len() - 2], "--");
        assert_eq!(args[args.len() - 1], "https://youtu.be/abc");
    }

    #[test]
    fn download_aceita_url_iniciada_por_hifen() {
        let args = argumentos_download(
            "-opcao-maliciosa",
            "video",
            "720",
            std::path::Path::new("/tmp"),
        );
        let pos_sep = args
            .iter()
            .position(|a| a == "--")
            .expect("deve ter separador --");
        assert_eq!(args[pos_sep + 1], "-opcao-maliciosa");
        assert_eq!(pos_sep + 2, args.len());
    }

    #[test]
    fn normaliza_modo_e_qualidade_do_download() {
        assert_eq!(normalizar_modo_download("audio"), "audio");
        assert_eq!(normalizar_modo_download(" AUDIO "), "audio");
        assert_eq!(normalizar_modo_download("video"), "video");
        assert_eq!(normalizar_modo_download("outro"), "video");

        assert_eq!(normalizar_qualidade_download("best"), "best");
        assert_eq!(normalizar_qualidade_download("1080"), "1080");
        assert_eq!(normalizar_qualidade_download("360"), "360");
        assert_eq!(normalizar_qualidade_download("invalida"), "720");
    }

    #[test]
    fn interpreta_linhas_de_progresso_do_download() {
        let (texto, progresso) = interpretar_linha_progresso_download(
            "[download]  42.3% of 10.00MiB at 1.23MiB/s ETA 00:05",
        )
        .expect("linha de progresso");
        assert!(texto.starts_with("[download]"));
        assert!((progresso - 42.3).abs() < 0.001);

        let (_, progresso) =
            interpretar_linha_progresso_download("[download]  12,5% of ~ 5.00MiB at Unknown speed")
                .expect("percentual com vírgula");
        assert!((progresso - 12.5).abs() < 0.001);

        let (_, progresso) =
            interpretar_linha_progresso_download("[download] Destination: video.mp4")
                .expect("linha de destino");
        assert_eq!(progresso, -1.0);

        assert!(interpretar_linha_progresso_download("   ").is_none());
        assert!(interpretar_linha_progresso_download("[youtube] extraindo").is_none());
    }

    #[test]
    fn detecta_falha_transitoria_de_inicio() {
        assert!(falha_transitoria_inicio(
            "no audio or video data played — acesso/stream negado pelo YouTube (HTTP 403)."
        ));
        assert!(falha_transitoria_inicio("HTTP Error 403: Forbidden"));
        assert!(falha_transitoria_inicio(
            "mpv não obteve stream válido (URL expirada, bloqueio do YouTube ou yt-dlp desatualizado)."
        ));
        assert!(!falha_transitoria_inicio(
            "YouTube pediu confirmação anti-bot. Atualize o yt-dlp"
        ));
        assert!(!falha_transitoria_inicio("This video is not available"));
        assert!(!falha_transitoria_inicio("private video"));
    }
}

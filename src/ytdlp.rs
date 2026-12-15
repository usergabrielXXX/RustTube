// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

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
}

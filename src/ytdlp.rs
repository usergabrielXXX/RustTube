// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use serde_json::Value;

use crate::video::VideoResumo;
use crate::{comando, erro::Erro};

/// Quantidade padrão de resultados devolvidos por busca.
pub const LIMITE_PADRAO: usize = 10;

/// Devolve a versão do yt-dlp instalado.
pub fn versao() -> Result<String, Erro> {
    Ok(comando::capturar("yt-dlp", &["--version"])?
        .trim()
        .to_string())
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
}

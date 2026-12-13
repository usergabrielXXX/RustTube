// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use serde_json::{json, Value};

use crate::youtube_account::api::cliente::{self, Metodo};
use crate::youtube_account::auth::armazenamento_tokens::Sessao;
use crate::youtube_account::erro::ErroConta;
use crate::youtube_account::modelos::{
    AvaliacaoVideo, Comentario, ContaInfo, Inscricao, PaginaComentarios, PaginaInscricoes,
};

/// Obtém o canal do usuário autenticado (`channels.list?mine=true`).
pub fn meu_canal(sessao: &Sessao) -> Result<ContaInfo, ErroConta> {
    let valor = cliente::chamar(
        sessao,
        Metodo::Get,
        "channels",
        &[("part", "snippet"), ("mine", "true")],
        None,
    )?;
    let item = valor
        .get("items")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .ok_or_else(|| ErroConta::RespostaInvalida {
            contexto: "canais (mine=true)".to_string(),
            motivo: "nenhum canal retornado para a conta autenticada".to_string(),
        })?;
    interpretar_canal(item)
}

fn interpretar_canal(item: &Value) -> Result<ContaInfo, ErroConta> {
    let snippet = &item["snippet"];
    let id_canal = item
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ErroConta::RespostaInvalida {
            contexto: "canal".to_string(),
            motivo: "id ausente".to_string(),
        })?
        .to_string();
    let titulo = snippet
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Canal")
        .to_string();
    let handle = snippet
        .get("customUrl")
        .and_then(Value::as_str)
        .map(str::to_string);
    let url_avatar = snippet
        .get("thumbnails")
        .and_then(|t| t.get("default").or_else(|| t.get("medium")))
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(ContaInfo {
        id_canal,
        titulo,
        handle,
        url_avatar,
    })
}

/// Lista inscrições do usuário autenticado.
pub fn listar_inscricoes(
    sessao: &Sessao,
    pagina: Option<&str>,
) -> Result<PaginaInscricoes, ErroConta> {
    let mut params: Vec<(&str, &str)> =
        vec![("part", "snippet"), ("mine", "true"), ("maxResults", "25")];
    if let Some(p) = pagina.filter(|p| !p.trim().is_empty()) {
        params.push(("pageToken", p));
    }
    let valor = cliente::chamar(sessao, Metodo::Get, "subscriptions", &params, None)?;
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(interpretar_inscricao).collect())
        .unwrap_or_default();
    let proxima_pagina = valor
        .get("nextPageToken")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(PaginaInscricoes {
        itens,
        proxima_pagina,
    })
}

fn interpretar_inscricao(item: &Value) -> Option<Inscricao> {
    let snippet = &item["snippet"];
    let recurso = snippet.get("resourceId")?;
    let id_canal = recurso.get("channelId")?.as_str()?.to_string();
    let titulo_canal = snippet
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Canal")
        .to_string();
    Some(Inscricao {
        id_inscricao: item
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        id_canal,
        titulo_canal,
        descricao: snippet
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string),
        url_avatar: snippet
            .get("thumbnails")
            .and_then(|t| t.get("default"))
            .and_then(|t| t.get("url"))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Inscreve no canal (requer escopo de gerenciamento).
pub fn inscrever(sessao: &Sessao, id_canal: &str) -> Result<(), ErroConta> {
    let id_canal = id_canal.trim();
    if id_canal.is_empty() {
        return Err(ErroConta::RespostaInvalida {
            contexto: "inscrever".to_string(),
            motivo: "id do canal vazio".to_string(),
        });
    }
    let body = json!({
        "snippet": {
            "resourceId": {
                "kind": "youtube#channel",
                "channelId": id_canal
            }
        }
    });
    cliente::chamar(
        sessao,
        Metodo::Post,
        "subscriptions",
        &[("part", "snippet")],
        Some(&body),
    )?;
    Ok(())
}

/// Cancela inscrição pelo ID da inscrição.
pub fn cancelar_inscricao(sessao: &Sessao, id_inscricao: &str) -> Result<(), ErroConta> {
    let id_inscricao = id_inscricao.trim();
    if id_inscricao.is_empty() {
        return Err(ErroConta::RespostaInvalida {
            contexto: "cancelar inscrição".to_string(),
            motivo: "id da inscrição vazio".to_string(),
        });
    }
    cliente::chamar(
        sessao,
        Metodo::Delete,
        "subscriptions",
        &[("id", id_inscricao)],
        None,
    )?;
    Ok(())
}

/// Avalia um vídeo.
pub fn avaliar_video(
    sessao: &Sessao,
    id_video: &str,
    avaliacao: AvaliacaoVideo,
) -> Result<(), ErroConta> {
    let id_video = id_video.trim();
    if id_video.is_empty() {
        return Err(ErroConta::RespostaInvalida {
            contexto: "avaliar vídeo".to_string(),
            motivo: "id do vídeo vazio".to_string(),
        });
    }
    let rating = match avaliacao {
        AvaliacaoVideo::Gostei => "like",
        AvaliacaoVideo::Nenhuma => "none",
    };
    cliente::chamar(
        sessao,
        Metodo::Post,
        "videos/rate",
        &[("id", id_video), ("rating", rating)],
        None,
    )?;
    Ok(())
}

/// Lista comentários de nível superior de um vídeo (público; pode usar sessão).
pub fn listar_comentarios(
    sessao: &Sessao,
    id_video: &str,
    pagina: Option<&str>,
) -> Result<PaginaComentarios, ErroConta> {
    let mut params: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("videoId", id_video),
        ("maxResults", "20"),
        ("textFormat", "plainText"),
    ];
    if let Some(p) = pagina.filter(|p| !p.trim().is_empty()) {
        params.push(("pageToken", p));
    }
    let valor = cliente::chamar(sessao, Metodo::Get, "commentThreads", &params, None)?;
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(interpretar_thread_comentario).collect())
        .unwrap_or_default();
    let proxima_pagina = valor
        .get("nextPageToken")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(PaginaComentarios {
        itens,
        proxima_pagina,
    })
}

fn interpretar_thread_comentario(item: &Value) -> Option<Comentario> {
    let sn = item
        .get("snippet")?
        .get("topLevelComment")?
        .get("snippet")?;
    Some(Comentario {
        id: item
            .get("snippet")
            .and_then(|s| s.get("topLevelComment"))
            .and_then(|c| c.get("id"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        autor: sn
            .get("authorDisplayName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        texto: sn
            .get("textDisplay")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        publicado_em: sn
            .get("publishedAt")
            .and_then(Value::as_str)
            .map(str::to_string),
        id_pai: None,
    })
}

/// Publica comentário no vídeo.
pub fn comentar(sessao: &Sessao, id_video: &str, texto: &str) -> Result<Comentario, ErroConta> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(ErroConta::RespostaInvalida {
            contexto: "comentar".to_string(),
            motivo: "texto vazio".to_string(),
        });
    }
    let body = json!({
        "snippet": {
            "videoId": id_video,
            "topLevelComment": { "snippet": { "textOriginal": texto } }
        }
    });
    let valor = cliente::chamar(
        sessao,
        Metodo::Post,
        "commentThreads",
        &[("part", "snippet")],
        Some(&body),
    )?;
    interpretar_thread_comentario(&valor).ok_or_else(|| ErroConta::RespostaInvalida {
        contexto: "comentar".to_string(),
        motivo: "resposta sem comentário".to_string(),
    })
}

/// Responde a um comentário.
pub fn responder_comentario(
    sessao: &Sessao,
    id_pai: &str,
    texto: &str,
) -> Result<Comentario, ErroConta> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(ErroConta::RespostaInvalida {
            contexto: "responder comentário".to_string(),
            motivo: "texto vazio".to_string(),
        });
    }
    let body = json!({
        "snippet": {
            "parentId": id_pai,
            "textOriginal": texto
        }
    });
    let valor = cliente::chamar(
        sessao,
        Metodo::Post,
        "comments",
        &[("part", "snippet")],
        Some(&body),
    )?;
    let sn = &valor["snippet"];
    Ok(Comentario {
        id: valor
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        autor: sn
            .get("authorDisplayName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        texto: sn
            .get("textDisplay")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        publicado_em: sn
            .get("publishedAt")
            .and_then(Value::as_str)
            .map(str::to_string),
        id_pai: Some(id_pai.to_string()),
    })
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn interpreta_canal() {
        let v = json!({"id":"UC1","snippet":{"title":"Meu Canal","customUrl":"@eu","thumbnails":{"default":{"url":"http://img"}}}});
        let c = interpretar_canal(&v).expect("canal");
        assert_eq!(c.id_canal, "UC1");
        assert_eq!(c.titulo, "Meu Canal");
        assert_eq!(c.handle.as_deref(), Some("@eu"));
    }

    #[test]
    fn interpreta_inscricao() {
        let v = json!({"id":"sub1","snippet":{"title":"Canal X","resourceId":{"channelId":"UCX"},"description":"d"}});
        let i = interpretar_inscricao(&v).expect("inscricao");
        assert_eq!(i.id_inscricao, "sub1");
        assert_eq!(i.id_canal, "UCX");
        assert_eq!(i.titulo_canal, "Canal X");
    }

    #[test]
    fn rejeita_texto_vazio() {
        let sessao = Sessao {
            access_token: "x".into(),
            refresh_token: None,
            expira_em_unix: None,
            escopos: vec![],
            tipo_token: "Bearer".into(),
        };
        let e = comentar(&sessao, "vid", "   ").unwrap_err();
        assert!(matches!(e, ErroConta::RespostaInvalida { .. }));
    }
}

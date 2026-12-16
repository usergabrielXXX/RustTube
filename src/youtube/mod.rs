// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::comando;
use crate::configuracao;
use crate::erro::Erro;
use crate::video::VideoResumo;

/// Região usada nas buscas e tendências quando nenhuma é informada.
pub const REGIAO_PADRAO: &str = "BR";

/// A API devolve no máximo 50 itens por página.
const LIMITE_MAXIMO: usize = 50;

const BASE_API: &str = "https://www.googleapis.com/youtube/v3";

static CONTADOR_BUSCAS: AtomicU64 = AtomicU64::new(0);
static CONTADOR_DETALHES: AtomicU64 = AtomicU64::new(0);
static CONTADOR_LISTAGENS: AtomicU64 = AtomicU64::new(0);

/// Estatísticas simples de uso da API nesta sessão.
#[derive(Debug, Clone, Default)]
pub struct UsoApi {
    pub buscas: u64,
    pub detalhes_videos: u64,
    pub listagens: u64,
}

/// Retorna o uso estimado da API nesta sessão.
pub fn uso_api() -> UsoApi {
    UsoApi {
        buscas: CONTADOR_BUSCAS.load(Ordering::Relaxed),
        detalhes_videos: CONTADOR_DETALHES.load(Ordering::Relaxed),
        listagens: CONTADOR_LISTAGENS.load(Ordering::Relaxed),
    }
}

mod http;
mod miniaturas;
mod parsers;
#[cfg(test)]
mod testes;

pub(crate) use self::http::*;
pub(crate) use self::miniaturas::*;
pub(crate) use self::parsers::*;

/// Indica se a API pode ser usada (chave configurada).
pub fn configurada() -> bool {
    configuracao::tem_chave_youtube()
}

/// Vídeos em alta na região, opcionalmente filtrados por categoria.
///
/// Custa 1 unidade de cota por chamada, independentemente do limite.
pub fn em_alta(
    regiao: &str,
    categoria: Option<&str>,
    limite: usize,
) -> Result<Vec<VideoResumo>, Erro> {
    Ok(em_alta_pagina(regiao, categoria, limite, None, None)?.videos)
}

/// Tendências com suporte a paginação e idioma.
pub fn em_alta_pagina(
    regiao: &str,
    categoria: Option<&str>,
    limite: usize,
    idioma: Option<&str>,
    pagina: Option<&str>,
) -> Result<PaginaVideos, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros = vec![
        (
            "part",
            "snippet,contentDetails,statistics,status,liveStreamingDetails",
        ),
        ("chart", "mostPopular"),
        ("regionCode", regiao),
        ("maxResults", limite.as_str()),
        (
            "fields",
            "nextPageToken,items(id,snippet(title,description,channelTitle,channelId,publishedAt,categoryId,defaultLanguage,defaultAudioLanguage,liveBroadcastContent,thumbnails(default(url),medium(url),high(url),standard(url),maxres(url))),contentDetails(duration,definition,caption,regionRestriction(blocked,allowed)),statistics(viewCount,likeCount,commentCount),status(embeddable,license,containsSyntheticMedia),liveStreamingDetails(concurrentViewers))",
        ),
    ];

    if let Some(idioma) = idioma.filter(|valor| !valor.trim().is_empty()) {
        parametros.push(("hl", idioma));
    }
    if let Some(categoria) = categoria {
        parametros.push(("videoCategoryId", categoria));
    }
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }

    let resposta = requisitar("videos", &parametros)?;
    let videos = interpretar_lista(&resposta)?;
    let proxima_pagina = texto_opcional(&resposta, "nextPageToken");
    Ok(PaginaVideos {
        videos,
        proxima_pagina,
    })
}

/// Página de resultados da API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaginaVideos {
    pub videos: Vec<VideoResumo>,
    pub proxima_pagina: Option<String>,
}

/// Busca vídeos pela API oficial.
///
/// A busca usa o bucket próprio de 100 `search.list`/dia (1 por chamada); os
/// detalhes (duração, views e ao vivo) custam 1 unidade geral por até 50 vídeos.
/// Se os detalhes falharem, a lista básica da busca ainda é devolvida.
pub fn buscar(termo: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    Ok(buscar_pagina(termo, limite, None, None)?.videos)
}

/// Busca vídeos com suporte a paginação e idioma.
pub fn buscar_pagina(
    termo: &str,
    limite: usize,
    pagina: Option<&str>,
    idioma: Option<&str>,
) -> Result<PaginaVideos, Erro> {
    let termo = termo.trim();

    if termo.is_empty() {
        return Ok(PaginaVideos {
            videos: Vec::new(),
            proxima_pagina: None,
        });
    }

    let limite = limite.clamp(1, LIMITE_MAXIMO);
    let limite_texto = limite.to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("type", "video"),
        ("q", termo),
        ("regionCode", REGIAO_PADRAO),
        ("order", "relevance"),
        ("safeSearch", "moderate"),
        ("maxResults", limite_texto.as_str()),
        (
            "fields",
            "nextPageToken,items(id/videoId,snippet(title,channelTitle,channelId,publishedAt,liveBroadcastContent,thumbnails(default(url),medium(url),high(url),standard(url),maxres(url))))",
        ),
    ];
    if let Some(idioma) = idioma.filter(|valor| !valor.trim().is_empty()) {
        parametros.push(("relevanceLanguage", idioma));
    }
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }

    let resposta = requisitar("search", &parametros)?;

    let basicos = interpretar_busca(&resposta)?;
    let proxima_pagina = texto_opcional(&resposta, "nextPageToken");

    if basicos.is_empty() {
        return Ok(PaginaVideos {
            videos: basicos,
            proxima_pagina,
        });
    }

    let ids: Vec<String> = basicos.iter().map(|video| video.id.clone()).collect();

    let videos = match detalhes(&ids) {
        Ok(detalhados) => reordenar(detalhados, &ids),
        Err(_) => basicos,
    };
    Ok(PaginaVideos {
        videos,
        proxima_pagina,
    })
}

/// Completa os dados de vídeos a partir dos identificadores.
pub fn detalhes(ids: &[String]) -> Result<Vec<VideoResumo>, Erro> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    let lista = ids
        .iter()
        .take(LIMITE_MAXIMO)
        .cloned()
        .collect::<Vec<_>>()
        .join(",");

    let resposta = requisitar(
        "videos",
        &[
            (
                "part",
                "snippet,contentDetails,statistics,status,liveStreamingDetails",
            ),
            ("id", lista.as_str()),
            ("maxResults", "50"),
            (
                "fields",
                "items(id,snippet(title,description,channelTitle,channelId,publishedAt,categoryId,defaultLanguage,defaultAudioLanguage,liveBroadcastContent,thumbnails(default(url),medium(url),high(url),standard(url),maxres(url))),contentDetails(duration,definition,caption,regionRestriction(blocked,allowed)),statistics(viewCount,likeCount,commentCount),status(embeddable,license,containsSyntheticMedia),liveStreamingDetails(concurrentViewers))",
            ),
        ],
    )?;

    interpretar_lista(&resposta)
}

/// Lista categorias de vídeo disponíveis para a região.
pub fn categorias_video(regiao: &str, idioma: &str) -> Result<Vec<CategoriaVideo>, Erro> {
    let resposta = requisitar(
        "videoCategories",
        &[("part", "snippet"), ("regionCode", regiao), ("hl", idioma)],
    )?;
    Ok(interpretar_categorias(&resposta))
}

/// Obtém dados públicos de canais por ID.
#[allow(dead_code)]
pub fn canais_por_ids(ids: &[String]) -> Result<Vec<CanalResumo>, Erro> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    let lista = ids
        .iter()
        .take(LIMITE_MAXIMO)
        .cloned()
        .collect::<Vec<_>>()
        .join(",");

    let resposta = requisitar(
        "channels",
        &[
            ("part", "snippet,statistics,contentDetails"),
            ("id", lista.as_str()),
            ("maxResults", "50"),
        ],
    )?;
    Ok(interpretar_canais(&resposta))
}

/// Busca um canal público pelo handle (ex.: `@canal`).
pub fn canal_por_handle(handle: &str) -> Result<Option<CanalResumo>, Erro> {
    let handle = handle.trim();
    if handle.is_empty() {
        return Ok(None);
    }
    let handle = if handle.starts_with('@') {
        handle.to_string()
    } else {
        format!("@{handle}")
    };
    let resposta = requisitar(
        "channels",
        &[
            ("part", "snippet,statistics,contentDetails"),
            ("forHandle", handle.as_str()),
            ("maxResults", "1"),
        ],
    )?;
    Ok(interpretar_canais(&resposta).into_iter().next())
}

/// Busca um canal público pelo nome de usuário legado (`/user/...`).
pub fn canal_por_usuario(usuario: &str) -> Result<Option<CanalResumo>, Erro> {
    let usuario = usuario.trim();
    if usuario.is_empty() {
        return Ok(None);
    }
    let resposta = requisitar(
        "channels",
        &[
            ("part", "snippet,statistics,contentDetails"),
            ("forUsername", usuario),
            ("maxResults", "1"),
        ],
    )?;
    Ok(interpretar_canais(&resposta).into_iter().next())
}

/// Lista playlists públicas de um canal.
#[allow(dead_code)]
pub fn playlists_do_canal(id_canal: &str, limite: usize) -> Result<Vec<PlaylistResumo>, Erro> {
    Ok(playlists_do_canal_pagina(id_canal, limite, None)?.0)
}

/// Lista playlists públicas de um canal com paginação.
pub fn playlists_do_canal_pagina(
    id_canal: &str,
    limite: usize,
    pagina: Option<&str>,
) -> Result<(Vec<PlaylistResumo>, Option<String>), Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet,contentDetails"),
        ("channelId", id_canal),
        ("maxResults", limite.as_str()),
    ];
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }
    let resposta = requisitar("playlists", &parametros)?;
    let playlists = interpretar_playlists(&resposta);
    let proxima = texto_opcional(&resposta, "nextPageToken");
    Ok((playlists, proxima))
}

/// Lista vídeos de uma playlist (inclusive uploads do canal).
#[allow(dead_code)]
pub fn itens_playlist(id_playlist: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    Ok(itens_playlist_pagina(id_playlist, limite, None)?.videos)
}

/// Lista vídeos de uma playlist com paginação.
pub fn itens_playlist_pagina(
    id_playlist: &str,
    limite: usize,
    pagina: Option<&str>,
) -> Result<PaginaVideos, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet,contentDetails"),
        ("playlistId", id_playlist),
        ("maxResults", limite.as_str()),
    ];
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }
    let resposta = requisitar("playlistItems", &parametros)?;
    let basicos = interpretar_itens_playlist(&resposta)?;
    let proxima_pagina = texto_opcional(&resposta, "nextPageToken");
    if basicos.is_empty() {
        return Ok(PaginaVideos {
            videos: basicos,
            proxima_pagina,
        });
    }
    let ids: Vec<String> = basicos.iter().map(|v| v.id.clone()).collect();
    let videos = match detalhes(&ids) {
        Ok(detalhados) => reordenar(detalhados, &ids),
        Err(_) => basicos,
    };
    Ok(PaginaVideos {
        videos,
        proxima_pagina,
    })
}

/// Regiões suportadas pela API (para configuração).
#[allow(dead_code)]
pub fn regioes() -> Result<Vec<ItemI18n>, Erro> {
    let resposta = requisitar("i18nRegions", &[("part", "snippet"), ("hl", "pt_BR")])?;
    Ok(interpretar_i18n(&resposta, "gl"))
}

/// Idiomas suportados pela API (para configuração).
#[allow(dead_code)]
pub fn idiomas() -> Result<Vec<ItemI18n>, Erro> {
    let resposta = requisitar("i18nLanguages", &[("part", "snippet"), ("hl", "pt_BR")])?;
    Ok(interpretar_i18n(&resposta, "hl"))
}

/// Busca com filtros extras.
#[allow(dead_code)]
pub fn buscar_avancado(opcoes: &BuscaAvancada) -> Result<Vec<VideoResumo>, Erro> {
    Ok(buscar_avancado_pagina(opcoes, None)?.videos)
}

/// Busca com filtros extras e paginação.
pub fn buscar_avancado_pagina(
    opcoes: &BuscaAvancada,
    pagina: Option<&str>,
) -> Result<PaginaVideos, Erro> {
    let termo = opcoes.termo.trim();
    if termo.is_empty() && opcoes.canal_id.is_none() {
        return Ok(PaginaVideos {
            videos: Vec::new(),
            proxima_pagina: None,
        });
    }

    let limite = opcoes.limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("type", "video"),
        ("maxResults", limite.as_str()),
        ("safeSearch", "moderate"),
        (
            "fields",
            "nextPageToken,items(id/videoId,snippet(title,channelTitle,channelId,publishedAt,liveBroadcastContent,thumbnails(default(url),medium(url),high(url),standard(url),maxres(url))))",
        ),
    ];
    if !termo.is_empty() {
        parametros.push(("q", termo));
    }
    let regiao = opcoes.regiao.as_deref().unwrap_or(REGIAO_PADRAO);
    parametros.push(("regionCode", regiao));
    if let Some(idioma) = opcoes.idioma.as_deref() {
        parametros.push(("relevanceLanguage", idioma));
    }
    if let Some(ordem) = opcoes.ordem.as_deref() {
        parametros.push(("order", ordem));
    }
    if let Some(canal) = opcoes.canal_id.as_deref() {
        parametros.push(("channelId", canal));
    }
    if let Some(evento) = opcoes.evento_ao_vivo.as_deref() {
        parametros.push(("eventType", evento));
    }
    if let Some(duracao) = opcoes.duracao.as_deref() {
        parametros.push(("videoDuration", duracao));
    }
    if let Some(publicado_apos) = opcoes.publicado_apos.as_deref() {
        parametros.push(("publishedAfter", publicado_apos));
    }
    if let Some(definicao) = opcoes.definicao.as_deref() {
        parametros.push(("videoDefinition", definicao));
    }
    if let Some(legenda) = opcoes.legenda.as_deref() {
        parametros.push(("videoCaption", legenda));
    }
    if opcoes.incorporavel {
        parametros.push(("videoEmbeddable", "true"));
    }
    if let Some(categoria) = opcoes.categoria.as_deref() {
        parametros.push(("videoCategoryId", categoria));
    }
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }

    let resposta = requisitar("search", &parametros)?;
    let basicos = interpretar_busca(&resposta)?;
    let proxima_pagina = texto_opcional(&resposta, "nextPageToken");
    if basicos.is_empty() {
        return Ok(PaginaVideos {
            videos: basicos,
            proxima_pagina,
        });
    }
    let ids: Vec<String> = basicos.iter().map(|video| video.id.clone()).collect();
    let videos = match detalhes(&ids) {
        Ok(detalhados) => reordenar(detalhados, &ids),
        Err(_) => basicos,
    };
    Ok(PaginaVideos {
        videos,
        proxima_pagina,
    })
}

#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct BuscaAvancada {
    pub termo: String,
    pub limite: usize,
    pub regiao: Option<String>,
    pub idioma: Option<String>,
    pub ordem: Option<String>, // date, rating, relevance, title, viewCount
    pub canal_id: Option<String>,
    pub evento_ao_vivo: Option<String>, // live, completed, upcoming
    pub duracao: Option<String>,        // short, medium, long
    pub publicado_apos: Option<String>, // RFC3339
    pub definicao: Option<String>,      // high, standard
    pub legenda: Option<String>,        // closedCaption
    pub incorporavel: bool,
    pub categoria: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaVideo {
    pub id: String,
    pub titulo: String,
    pub atribuivel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct CanalResumo {
    pub id: String,
    pub titulo: String,
    pub descricao: Option<String>,
    pub miniatura: Option<String>,
    pub inscritos: Option<u64>,
    pub uploads_playlist: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct PlaylistResumo {
    pub id: String,
    pub titulo: String,
    pub canal: Option<String>,
    pub quantidade_videos: Option<u64>,
    pub miniatura: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub struct ItemI18n {
    pub codigo: String,
    pub nome: String,
}

/// Comentário público de um vídeo (lido via API key, sem OAuth).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComentarioVideo {
    /// ID do thread/comentário (usado para buscar respostas).
    pub id: Option<String>,
    pub autor: String,
    pub texto: String,
    pub curtidas: Option<u64>,
    pub publicado_em: Option<String>,
    pub respostas: Option<u64>,
}

/// Página de comentários públicos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaginaComentarios {
    pub comentarios: Vec<ComentarioVideo>,
    pub proxima_pagina: Option<String>,
}

/// Lista comentários públicos de um vídeo (sem login).
pub fn listar_comentarios_publicos(
    id_video: &str,
    limite: usize,
    pagina: Option<&str>,
    ordem: &str,
) -> Result<PaginaComentarios, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let ordem = match ordem {
        "time" => "time",
        _ => "relevance",
    };
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("videoId", id_video),
        ("maxResults", limite.as_str()),
        ("order", ordem),
        ("textFormat", "plainText"),
        (
            "fields",
            "nextPageToken,items(snippet(totalReplyCount,topLevelComment(id,snippet(authorDisplayName,textDisplay,textOriginal,likeCount,publishedAt))))",
        ),
    ];
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }
    let resposta = requisitar("commentThreads", &parametros)?;
    Ok(PaginaComentarios {
        comentarios: interpretar_comentarios(&resposta),
        proxima_pagina: texto_opcional(&resposta, "nextPageToken"),
    })
}

/// Lista respostas públicas de um comentário (sem login).
pub fn listar_respostas_comentario(
    id_comentario: &str,
    limite: usize,
    pagina: Option<&str>,
) -> Result<PaginaComentarios, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("parentId", id_comentario),
        ("maxResults", limite.as_str()),
        ("textFormat", "plainText"),
        (
            "fields",
            "nextPageToken,items(id,snippet(authorDisplayName,textDisplay,textOriginal,likeCount,publishedAt))",
        ),
    ];
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }
    let resposta = requisitar("comments", &parametros)?;
    Ok(PaginaComentarios {
        comentarios: interpretar_respostas(&resposta),
        proxima_pagina: texto_opcional(&resposta, "nextPageToken"),
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecaoCanal {
    pub id: String,
    pub titulo: Option<String>,
    pub tipo: String,
}

/// Lista seções (prateleiras) públicas de um canal.
pub fn secoes_canal(canal_id: &str) -> Result<Vec<SecaoCanal>, Erro> {
    let resposta = requisitar(
        "channelSections",
        &[
            ("part", "snippet,contentDetails"),
            ("channelId", canal_id),
            ("maxResults", "50"),
            (
                "fields",
                "items(id,snippet(type,title),contentDetails(playlists,channels))",
            ),
        ],
    )?;
    Ok(interpretar_secoes_canal(&resposta))
}

pub fn buscar_playlists_pagina(
    termo: &str,
    limite: usize,
    pagina: Option<&str>,
) -> Result<(Vec<PlaylistResumo>, Option<String>), Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("type", "playlist"),
        ("q", termo),
        ("maxResults", limite.as_str()),
        ("safeSearch", "moderate"),
        (
            "fields",
            "nextPageToken,items(id/playlistId,snippet(title,channelTitle,thumbnails(default(url),medium(url),high(url))))",
        ),
    ];
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }
    let resposta = requisitar("search", &parametros)?;
    let playlists = interpretar_playlists_busca(&resposta);
    let proxima = texto_opcional(&resposta, "nextPageToken");
    Ok((playlists, proxima))
}

pub fn buscar_canais_pagina(
    termo: &str,
    limite: usize,
    pagina: Option<&str>,
) -> Result<(Vec<CanalResumo>, Option<String>), Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("type", "channel"),
        ("q", termo),
        ("maxResults", limite.as_str()),
        ("safeSearch", "moderate"),
        (
            "fields",
            "nextPageToken,items(id/channelId,snippet(title,description,channelTitle,thumbnails(default(url),medium(url),high(url))))",
        ),
    ];
    if let Some(pagina) = pagina.filter(|p| !p.trim().is_empty()) {
        parametros.push(("pageToken", pagina));
    }
    let resposta = requisitar("search", &parametros)?;
    let canais = interpretar_canais_busca(&resposta);
    let proxima = texto_opcional(&resposta, "nextPageToken");
    Ok((canais, proxima))
}

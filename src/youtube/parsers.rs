// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

pub(crate) fn interpretar_categorias(valor: &Value) -> Vec<CategoriaVideo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    let snippet = item.get("snippet");
                    let titulo = snippet
                        .and_then(|s| s.get("title"))
                        .and_then(Value::as_str)?
                        .to_string();
                    let atribuivel = snippet
                        .and_then(|s| s.get("assignable"))
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    Some(CategoriaVideo {
                        id,
                        titulo,
                        atribuivel,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn interpretar_canais(valor: &Value) -> Vec<CanalResumo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    let snippet = item.get("snippet");
                    let titulo = snippet
                        .and_then(|s| s.get("title"))
                        .and_then(Value::as_str)?
                        .to_string();
                    let descricao = snippet
                        .and_then(|s| s.get("description"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let miniatura = snippet.and_then(escolher_miniatura);
                    let inscritos = item
                        .get("statistics")
                        .and_then(|s| s.get("subscriberCount"))
                        .and_then(|v| v.as_str())
                        .and_then(|t| t.parse::<u64>().ok());
                    let uploads_playlist = item
                        .get("contentDetails")
                        .and_then(|c| c.get("relatedPlaylists"))
                        .and_then(|r| r.get("uploads"))
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    Some(CanalResumo {
                        id,
                        titulo,
                        descricao,
                        miniatura,
                        inscritos,
                        uploads_playlist,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn interpretar_playlists(valor: &Value) -> Vec<PlaylistResumo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    let snippet = item.get("snippet")?;
                    let titulo = snippet.get("title")?.as_str()?.to_string();
                    let canal = snippet
                        .get("channelTitle")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let quantidade_videos = item
                        .get("contentDetails")
                        .and_then(|c| c.get("itemCount"))
                        .and_then(Value::as_u64);
                    let miniatura = escolher_miniatura(snippet);
                    Some(PlaylistResumo {
                        id,
                        titulo,
                        canal,
                        quantidade_videos,
                        miniatura,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn interpretar_itens_playlist(valor: &Value) -> Result<Vec<VideoResumo>, Erro> {
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| Erro::RespostaInvalida {
            programa: "API do YouTube".to_string(),
            motivo: "campo `items` ausente ou inválido".to_string(),
        })?;

    Ok(itens.iter().filter_map(interpretar_item_playlist).collect())
}

pub(crate) fn interpretar_item_playlist(item: &Value) -> Option<VideoResumo> {
    let snippet = item.get("snippet")?;
    let id = snippet
        .get("resourceId")
        .and_then(|r| r.get("videoId"))
        .and_then(Value::as_str)
        .or_else(|| {
            item.get("contentDetails")
                .and_then(|c| c.get("videoId"))
                .and_then(Value::as_str)
        })?
        .to_string();
    let titulo = snippet.get("title")?.as_str()?.to_string();
    let canal = snippet
        .get("channelTitle")
        .or_else(|| snippet.get("videoOwnerChannelTitle"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let canal_id = snippet
        .get("channelId")
        .or_else(|| snippet.get("videoOwnerChannelId"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let publicado_em = snippet
        .get("publishedAt")
        .and_then(Value::as_str)
        .map(str::to_string);
    let miniatura = escolher_miniatura(snippet);

    Some(VideoResumo {
        url: VideoResumo::url_do_id(&id),
        id,
        titulo,
        canal,
        canal_id,
        duracao_segundos: None,
        visualizacoes: None,
        publicado_em,
        ao_vivo: false,
        miniatura,
        descricao: None,
        curtidas: None,
        contagem_comentarios: None,
        legendas: false,
        hd: false,
        incorporavel: None,
        espectadores_ao_vivo: None,
        restricao_regional: None,
        idioma: None,
        licenca: None,
        categoria_id: None,
        conteudo_sintetico: None,
    })
}

pub(crate) fn interpretar_i18n(valor: &Value, chave_id: &str) -> Vec<ItemI18n> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let codigo = item.get("id")?.as_str()?.to_string();
                    let nome = item
                        .get("snippet")
                        .and_then(|s| s.get("name"))
                        .and_then(Value::as_str)
                        .or_else(|| {
                            if chave_id == "gl" {
                                item.get("snippet")
                                    .and_then(|s| s.get("gl"))
                                    .and_then(Value::as_str)
                            } else {
                                None
                            }
                        })?
                        .to_string();
                    Some(ItemI18n { codigo, nome })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn interpretar_lista(valor: &Value) -> Result<Vec<VideoResumo>, Erro> {
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| Erro::RespostaInvalida {
            programa: "API do YouTube".to_string(),
            motivo: "campo \"items\" ausente".to_string(),
        })?;

    Ok(itens.iter().filter_map(interpretar_video).collect())
}

pub(crate) fn interpretar_busca(valor: &Value) -> Result<Vec<VideoResumo>, Erro> {
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| Erro::RespostaInvalida {
            programa: "API do YouTube".to_string(),
            motivo: "campo \"items\" ausente".to_string(),
        })?;

    Ok(itens
        .iter()
        .filter_map(|item| {
            let id = item.get("id")?.get("videoId")?.as_str()?;
            let snippet = item.get("snippet")?;
            montar_video(id, snippet, None, false)
        })
        .collect())
}

pub(crate) fn interpretar_video(item: &Value) -> Option<VideoResumo> {
    let id = item.get("id")?.as_str()?;
    let snippet = item.get("snippet")?;
    let detalhes = item.get("contentDetails");
    let estatisticas = item.get("statistics");

    let bruto = detalhes
        .and_then(|detalhes| detalhes.get("duration"))
        .and_then(Value::as_str);

    let ao_vivo = eh_ao_vivo(snippet, bruto);
    let duracao = if ao_vivo {
        None
    } else {
        bruto.and_then(duracao_iso8601)
    };

    let visualizacoes = estatisticas
        .and_then(|estatisticas| estatisticas.get("viewCount"))
        .and_then(Value::as_str)
        .and_then(|texto| texto.parse().ok());
    let curtidas = estatisticas
        .and_then(|e| e.get("likeCount"))
        .and_then(Value::as_str)
        .and_then(|t| t.parse().ok());
    let contagem_comentarios = estatisticas
        .and_then(|e| e.get("commentCount"))
        .and_then(Value::as_str)
        .and_then(|t| t.parse().ok());
    let legendas = detalhes
        .and_then(|d| d.get("caption"))
        .and_then(Value::as_str)
        .map(|valor| valor == "true")
        .unwrap_or(false);
    let hd = detalhes
        .and_then(|d| d.get("definition"))
        .and_then(Value::as_str)
        .map(|valor| valor == "hd")
        .unwrap_or(false);
    let status = item.get("status");
    let incorporavel = status
        .and_then(|status| status.get("embeddable"))
        .and_then(Value::as_bool);
    let licenca = status
        .and_then(|status| status.get("license"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let conteudo_sintetico = status
        .and_then(|status| status.get("containsSyntheticMedia"))
        .and_then(Value::as_bool);
    let espectadores_ao_vivo = item
        .get("liveStreamingDetails")
        .and_then(|detalhes| detalhes.get("concurrentViewers"))
        .and_then(Value::as_str)
        .and_then(|texto| texto.parse().ok());
    let restricao_regional = detalhes.and_then(descrever_restricao);

    montar_video(id, snippet, duracao, ao_vivo).map(|mut video| {
        video.visualizacoes = visualizacoes;
        video.curtidas = curtidas;
        video.contagem_comentarios = contagem_comentarios;
        video.legendas = legendas;
        video.hd = hd;
        video.incorporavel = incorporavel;
        video.espectadores_ao_vivo = espectadores_ao_vivo;
        video.restricao_regional = restricao_regional;
        video.licenca = licenca;
        video.conteudo_sintetico = conteudo_sintetico;
        video
    })
}

/// Resume `contentDetails.regionRestriction` para exibição na interface.
fn descrever_restricao(detalhes: &Value) -> Option<String> {
    let restricao = detalhes.get("regionRestriction")?;
    let lista = |chave: &str| -> Vec<String> {
        restricao
            .get(chave)
            .and_then(Value::as_array)
            .map(|itens| {
                itens
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };

    let bloqueadas = lista("blocked");
    if !bloqueadas.is_empty() {
        return Some(format!("Bloqueado em: {}", resumir_regioes(&bloqueadas)));
    }
    let permitidas = lista("allowed");
    if !permitidas.is_empty() {
        return Some(format!(
            "Disponível somente em: {}",
            resumir_regioes(&permitidas)
        ));
    }
    None
}

fn resumir_regioes(regioes: &[String]) -> String {
    const LIMITE: usize = 8;
    if regioes.len() > LIMITE {
        format!(
            "{} e mais {}",
            regioes[..LIMITE].join(", "),
            regioes.len() - LIMITE
        )
    } else {
        regioes.join(", ")
    }
}

pub(crate) fn montar_video(
    id: &str,
    snippet: &Value,
    duracao_segundos: Option<u64>,
    ao_vivo: bool,
) -> Option<VideoResumo> {
    let idioma =
        texto(snippet, "defaultAudioLanguage").or_else(|| texto(snippet, "defaultLanguage"));
    let categoria_id = texto(snippet, "categoryId");
    Some(VideoResumo {
        id: id.to_string(),
        titulo: texto(snippet, "title")?,
        canal: texto(snippet, "channelTitle"),
        canal_id: texto(snippet, "channelId"),
        duracao_segundos,
        visualizacoes: None,
        publicado_em: texto(snippet, "publishedAt"),
        ao_vivo,
        url: VideoResumo::url_do_id(id),
        miniatura: escolher_miniatura(snippet),
        descricao: texto(snippet, "description"),
        curtidas: None,
        contagem_comentarios: None,
        legendas: false,
        hd: false,
        incorporavel: None,
        espectadores_ao_vivo: None,
        restricao_regional: None,
        idioma,
        licenca: None,
        categoria_id,
        conteudo_sintetico: None,
    })
}

pub(crate) fn eh_ao_vivo(snippet: &Value, duracao: Option<&str>) -> bool {
    let status = snippet
        .get("liveBroadcastContent")
        .and_then(Value::as_str)
        .unwrap_or("none");

    status == "live" || duracao == Some("P0D")
}

pub(crate) fn interpretar_comentarios(valor: &Value) -> Vec<ComentarioVideo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let topo = item.get("snippet")?.get("topLevelComment")?;
                    let id = topo.get("id").and_then(Value::as_str).map(str::to_string);
                    let sn = topo.get("snippet")?;
                    montar_comentario(id, sn, item.get("snippet")?.get("totalReplyCount"))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Interpreta respostas de `comments.list` (filhas de um thread).
pub(crate) fn interpretar_respostas(valor: &Value) -> Vec<ComentarioVideo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id").and_then(Value::as_str).map(str::to_string);
                    let sn = item.get("snippet")?;
                    montar_comentario(id, sn, None)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn montar_comentario(
    id: Option<String>,
    sn: &Value,
    respostas: Option<&Value>,
) -> Option<ComentarioVideo> {
    let autor = sn
        .get("authorDisplayName")
        .and_then(Value::as_str)
        .unwrap_or("Usuário")
        .to_string();
    let texto = sn
        .get("textDisplay")
        .or_else(|| sn.get("textOriginal"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if texto.trim().is_empty() {
        return None;
    }
    let curtidas = sn.get("likeCount").and_then(Value::as_u64);
    let publicado_em = sn
        .get("publishedAt")
        .and_then(Value::as_str)
        .map(str::to_string);
    let respostas = respostas.and_then(Value::as_u64);
    Some(ComentarioVideo {
        id,
        autor,
        texto,
        curtidas,
        publicado_em,
        respostas,
    })
}

pub(crate) fn escolher_miniatura(snippet: &Value) -> Option<String> {
    let miniaturas = snippet.get("thumbnails")?;

    // `standard` (640x480) já sobra para os cartões de ~368 px e usa bem menos
    // memória que `maxres` (1280x720). O `ContentFit::Cover` remove as faixas
    // pretas das miniaturas 4:3.
    for tamanho in ["standard", "high", "maxres", "medium", "default"] {
        if let Some(url) = miniaturas
            .get(tamanho)
            .and_then(|miniatura| miniatura.get("url"))
            .and_then(Value::as_str)
        {
            return Some(url.to_string());
        }
    }

    None
}

pub(crate) fn reordenar(videos: Vec<VideoResumo>, ids: &[String]) -> Vec<VideoResumo> {
    let mut por_id: HashMap<String, VideoResumo> = videos
        .into_iter()
        .map(|video| (video.id.clone(), video))
        .collect();

    ids.iter().filter_map(|id| por_id.remove(id)).collect()
}

/// Converte duração ISO 8601 (`PT13M12S`) em segundos.
pub fn duracao_iso8601(texto: &str) -> Option<u64> {
    let texto = texto.strip_prefix('P')?;

    if texto.is_empty() {
        return None;
    }

    let (data, tempo) = match texto.split_once('T') {
        Some((data, tempo)) => (data, Some(tempo)),
        None => (texto, None),
    };

    let mut total = 0u64;

    if let Some(dias) = data.strip_suffix('D') {
        total += dias.parse::<u64>().ok()?.checked_mul(86_400)?;
    } else if !data.is_empty() && data != "0" {
        return None;
    }

    if let Some(tempo) = tempo {
        if tempo.is_empty() {
            return None;
        }

        let mut numero = String::new();

        for caractere in tempo.chars() {
            if caractere.is_ascii_digit() {
                numero.push(caractere);
                continue;
            }

            let valor: u64 = numero.parse().ok()?;
            numero.clear();

            match caractere {
                'H' => total += valor.checked_mul(3_600)?,
                'M' => total += valor.checked_mul(60)?,
                'S' => total += valor,
                _ => return None,
            }
        }

        if !numero.is_empty() {
            return None;
        }
    }

    Some(total)
}

pub(crate) fn interpretar_playlists_busca(valor: &Value) -> Vec<PlaylistResumo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item
                        .get("id")
                        .and_then(|id| id.get("playlistId"))
                        .and_then(Value::as_str)?
                        .to_string();
                    let snippet = item.get("snippet")?;
                    let titulo = snippet.get("title")?.as_str()?.to_string();
                    let canal = snippet
                        .get("channelTitle")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    let miniatura = escolher_miniatura(snippet);
                    Some(PlaylistResumo {
                        id,
                        titulo,
                        canal,
                        quantidade_videos: None,
                        miniatura,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn interpretar_canais_busca(valor: &Value) -> Vec<CanalResumo> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item
                        .get("id")
                        .and_then(|id| id.get("channelId"))
                        .and_then(Value::as_str)?
                        .to_string();
                    let snippet = item.get("snippet")?;
                    let titulo = snippet
                        .get("title")
                        .or_else(|| snippet.get("channelTitle"))
                        .and_then(Value::as_str)?
                        .to_string();
                    Some(CanalResumo {
                        id,
                        titulo,
                        descricao: snippet
                            .get("description")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        miniatura: escolher_miniatura(snippet),
                        inscritos: None,
                        uploads_playlist: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn interpretar_secoes_canal(valor: &Value) -> Vec<SecaoCanal> {
    valor
        .get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("id")?.as_str()?.to_string();
                    let snippet = item.get("snippet");
                    let tipo = snippet
                        .and_then(|s| s.get("type"))
                        .and_then(Value::as_str)
                        .unwrap_or("desconhecida")
                        .to_string();
                    let titulo = snippet
                        .and_then(|s| s.get("title"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(str::to_string);
                    Some(SecaoCanal { id, titulo, tipo })
                })
                .collect()
        })
        .unwrap_or_default()
}

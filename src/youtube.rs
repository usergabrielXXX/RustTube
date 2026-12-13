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

static CONTADOR_TEMPORARIO: AtomicU64 = AtomicU64::new(0);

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
    Ok(em_alta_pagina(regiao, categoria, limite, None)?.videos)
}

/// Tendências com suporte a paginação.
pub fn em_alta_pagina(
    regiao: &str,
    categoria: Option<&str>,
    limite: usize,
    pagina: Option<&str>,
) -> Result<PaginaVideos, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros = vec![
        ("part", "snippet,contentDetails,statistics"),
        ("chart", "mostPopular"),
        ("regionCode", regiao),
        ("maxResults", limite.as_str()),
    ];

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
/// A busca custa 100 unidades; os detalhes (duração, views e ao vivo) custam
/// mais 1 unidade por até 50 vídeos. Se os detalhes falharem, a lista básica da
/// busca ainda é devolvida.
pub fn buscar(termo: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    Ok(buscar_pagina(termo, limite, None)?.videos)
}

/// Busca vídeos com suporte a paginação.
pub fn buscar_pagina(
    termo: &str,
    limite: usize,
    pagina: Option<&str>,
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
    ];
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
            ("part", "snippet,contentDetails,statistics"),
            ("id", lista.as_str()),
            ("maxResults", "50"),
        ],
    )?;

    interpretar_lista(&resposta)
}

/// Lista categorias de vídeo disponíveis para a região.
pub fn categorias_video(regiao: &str) -> Result<Vec<CategoriaVideo>, Erro> {
    let resposta = requisitar(
        "videoCategories",
        &[("part", "snippet"), ("regionCode", regiao), ("hl", "pt_BR")],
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

/// Lista playlists públicas de um canal.
#[allow(dead_code)]
pub fn playlists_do_canal(id_canal: &str, limite: usize) -> Result<Vec<PlaylistResumo>, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let resposta = requisitar(
        "playlists",
        &[
            ("part", "snippet,contentDetails"),
            ("channelId", id_canal),
            ("maxResults", limite.as_str()),
        ],
    )?;
    Ok(interpretar_playlists(&resposta))
}

/// Lista vídeos de uma playlist (inclusive uploads do canal).
#[allow(dead_code)]
pub fn itens_playlist(id_playlist: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    let limite = limite.clamp(1, LIMITE_MAXIMO).to_string();
    let resposta = requisitar(
        "playlistItems",
        &[
            ("part", "snippet,contentDetails"),
            ("playlistId", id_playlist),
            ("maxResults", limite.as_str()),
        ],
    )?;
    let basicos = interpretar_itens_playlist(&resposta)?;
    if basicos.is_empty() {
        return Ok(basicos);
    }
    let ids: Vec<String> = basicos.iter().map(|v| v.id.clone()).collect();
    match detalhes(&ids) {
        Ok(detalhados) => Ok(reordenar(detalhados, &ids)),
        Err(_) => Ok(basicos),
    }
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
    if termo.is_empty() && opcoes.canal_id.is_none() && opcoes.relacionado_a.is_none() {
        return Ok(PaginaVideos {
            videos: Vec::new(),
            proxima_pagina: None,
        });
    }

    let limite = opcoes.limite.clamp(1, LIMITE_MAXIMO).to_string();
    let mut parametros: Vec<(&str, &str)> = vec![
        ("part", "snippet"),
        ("type", opcoes.tipo.as_deref().unwrap_or("video")),
        ("maxResults", limite.as_str()),
        ("safeSearch", "moderate"),
    ];
    if !termo.is_empty() {
        parametros.push(("q", termo));
    }
    let regiao = opcoes.regiao.as_deref().unwrap_or(REGIAO_PADRAO);
    parametros.push(("regionCode", regiao));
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
    if let Some(relacionado) = opcoes.relacionado_a.as_deref() {
        parametros.push(("relatedToVideoId", relacionado));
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
    pub ordem: Option<String>, // date, rating, relevance, title, viewCount
    pub canal_id: Option<String>,
    pub evento_ao_vivo: Option<String>, // live, completed, upcoming
    pub duracao: Option<String>,        // short, medium, long
    pub publicado_apos: Option<String>, // RFC3339
    pub relacionado_a: Option<String>,
    pub tipo: Option<String>, // video, channel, playlist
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

/// Devolve o caminho do cache de miniaturas.
pub fn caminho_miniaturas() -> PathBuf {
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

    base.join("rusttube").join("miniaturas")
}

/// Caminho local da miniatura de um vídeo.
pub fn caminho_miniatura(id: &str) -> PathBuf {
    caminho_miniaturas().join(format!("{}.jpg", identificar(id)))
}

/// Baixa a miniatura para o cache, se ainda não existir.
///
/// Se a imagem principal falhar (alguns vídeos não têm `maxres`), tenta a
/// miniatura padrão do YouTube. Devolve `None` em caso de falha, para a
/// interface usar o cartão neutro.
pub fn baixar_miniatura(url: &str, id: &str) -> Option<PathBuf> {
    let destino = caminho_miniatura(id);

    if destino.is_file() {
        return Some(destino);
    }

    let diretorio = caminho_miniaturas();
    criar_diretorio(&diretorio).ok()?;

    let numero = CONTADOR_TEMPORARIO.fetch_add(1, Ordering::Relaxed);
    let temporario = destino.with_extension(format!("jpg.tmp-{}-{numero}", std::process::id()));
    let _ = fs::remove_file(&temporario);

    if baixar(url, &temporario).is_err() {
        let reserva = format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", identificar(id));
        if baixar(&reserva, &temporario).is_err() {
            let _ = fs::remove_file(&temporario);
            return None;
        }
    }

    match fs::rename(&temporario, &destino) {
        Ok(()) => Some(destino),
        Err(_) if destino.is_file() => {
            let _ = fs::remove_file(&temporario);
            Some(destino)
        }
        Err(_) => {
            let _ = fs::remove_file(&temporario);
            None
        }
    }
}

fn baixar(url: &str, destino: &Path) -> Result<(), Erro> {
    let destino = destino.to_string_lossy().to_string();

    comando::capturar(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "30",
            "--output",
            destino.as_str(),
            url,
        ],
    )?;

    Ok(())
}

fn criar_diretorio(caminho: &Path) -> Result<(), Erro> {
    match fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(caminho)
    {
        Ok(()) => Ok(()),
        Err(fonte) if fonte.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(fonte) => Err(Erro::Ambiente {
            descricao: format!("o diretório {}", caminho.display()),
            fonte,
        }),
    }
}

/// Executa uma chamada à API e devolve o JSON já validado.
///
/// A chave vai por cabeçalho, escrito na entrada padrão do `curl`, para não
/// aparecer na lista de processos nem em URLs.
fn requisitar(recurso: &str, parametros: &[(&str, &str)]) -> Result<Value, Erro> {
    let chave = configuracao::chave_youtube().ok_or(Erro::ChaveApiAusente)?;
    let url = format!("{BASE_API}/{recurso}");

    let mut argumentos: Vec<String> = vec![
        "--silent".to_string(),
        "--show-error".to_string(),
        "--compressed".to_string(),
        "--max-time".to_string(),
        "25".to_string(),
        "--header".to_string(),
        "@-".to_string(),
        "--get".to_string(),
        url,
    ];

    for (nome, valor) in parametros {
        argumentos.push("--data-urlencode".to_string());
        argumentos.push(format!("{nome}={valor}"));
    }

    let referencias: Vec<&str> = argumentos.iter().map(String::as_str).collect();
    let cabecalhos = format!("X-Goog-Api-Key: {chave}\nAccept: application/json\n");
    let saida = comando::capturar_com_entrada("curl", &referencias, &cabecalhos)?;

    let valor: Value = serde_json::from_str(&saida).map_err(|fonte| Erro::RespostaInvalida {
        programa: "API do YouTube".to_string(),
        motivo: format!("JSON inválido: {fonte}"),
    })?;

    if let Some(erro) = erro_da_api(&valor) {
        return Err(erro);
    }

    Ok(valor)
}

fn interpretar_categorias(valor: &Value) -> Vec<CategoriaVideo> {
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

fn interpretar_canais(valor: &Value) -> Vec<CanalResumo> {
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
                    let miniatura = snippet
                        .and_then(|s| s.get("thumbnails"))
                        .and_then(escolher_miniatura);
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

fn interpretar_playlists(valor: &Value) -> Vec<PlaylistResumo> {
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

fn interpretar_itens_playlist(valor: &Value) -> Result<Vec<VideoResumo>, Erro> {
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| Erro::RespostaInvalida {
            programa: "API do YouTube".to_string(),
            motivo: "campo `items` ausente ou inválido".to_string(),
        })?;

    Ok(itens.iter().filter_map(interpretar_item_playlist).collect())
}

fn interpretar_item_playlist(item: &Value) -> Option<VideoResumo> {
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
    })
}

fn interpretar_i18n(valor: &Value, chave_id: &str) -> Vec<ItemI18n> {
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

fn erro_da_api(valor: &Value) -> Option<Erro> {
    let erro = valor.get("error")?;
    let codigo = erro.get("code").and_then(Value::as_u64).unwrap_or(0) as u16;

    let detalhe = erro
        .get("errors")
        .and_then(Value::as_array)
        .and_then(|lista| lista.first());

    let motivo = detalhe
        .and_then(|detalhe| detalhe.get("reason"))
        .and_then(Value::as_str)
        .unwrap_or("desconhecido")
        .to_string();

    let mensagem = erro
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("sem detalhes")
        .to_string();

    Some(Erro::ApiYouTube {
        codigo,
        motivo,
        mensagem,
    })
}

fn interpretar_lista(valor: &Value) -> Result<Vec<VideoResumo>, Erro> {
    let itens = valor
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| Erro::RespostaInvalida {
            programa: "API do YouTube".to_string(),
            motivo: "campo \"items\" ausente".to_string(),
        })?;

    Ok(itens.iter().filter_map(interpretar_video).collect())
}

fn interpretar_busca(valor: &Value) -> Result<Vec<VideoResumo>, Erro> {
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

fn interpretar_video(item: &Value) -> Option<VideoResumo> {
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

    montar_video(id, snippet, duracao, ao_vivo).map(|mut video| {
        video.visualizacoes = visualizacoes;
        video
    })
}

fn montar_video(
    id: &str,
    snippet: &Value,
    duracao_segundos: Option<u64>,
    ao_vivo: bool,
) -> Option<VideoResumo> {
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
    })
}

fn eh_ao_vivo(snippet: &Value, duracao: Option<&str>) -> bool {
    let status = snippet
        .get("liveBroadcastContent")
        .and_then(Value::as_str)
        .unwrap_or("none");

    status == "live" || duracao == Some("P0D")
}

fn texto_opcional(valor: &Value, chave: &str) -> Option<String> {
    valor
        .get(chave)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn texto(valor: &Value, chave: &str) -> Option<String> {
    valor
        .get(chave)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(str::to_string)
}

fn escolher_miniatura(snippet: &Value) -> Option<String> {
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

fn reordenar(videos: Vec<VideoResumo>, ids: &[String]) -> Vec<VideoResumo> {
    let mut por_id: HashMap<String, VideoResumo> = videos
        .into_iter()
        .map(|video| (video.id.clone(), video))
        .collect();

    ids.iter().filter_map(|id| por_id.remove(id)).collect()
}

fn identificar(id: &str) -> String {
    id.chars()
        .filter(|caractere| {
            caractere.is_ascii_alphanumeric() || *caractere == '-' || *caractere == '_'
        })
        .collect()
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

#[cfg(test)]
mod testes {
    use super::*;

    const LISTA_EXEMPLO: &str = r#"{
        "items": [
            {
                "id": "TR_UpNvqrds",
                "snippet": {
                    "title": "DIREITA ENTRA EM GUERRA CIVIL",
                    "channelTitle": "Desmascarando",
                    "channelId": "UC123",
                    "publishedAt": "2026-12-10T18:19:00Z",
                    "liveBroadcastContent": "none",
                    "thumbnails": {
                        "medium": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/mqdefault.jpg"},
                        "high": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/hqdefault.jpg"},
                        "standard": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/sddefault.jpg"},
                        "maxres": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/maxresdefault.jpg"}
                    }
                },
                "contentDetails": {"duration": "PT15M16S"},
                "statistics": {"viewCount": "57000"}
            },
            {
                "id": "ao-vivo",
                "snippet": {
                    "title": "Jornal ao vivo",
                    "channelTitle": "Notícias",
                    "publishedAt": "2026-12-10T20:00:00Z",
                    "liveBroadcastContent": "live"
                },
                "contentDetails": {"duration": "P0D"},
                "statistics": {"viewCount": "1234"}
            }
        ]
    }"#;

    const BUSCA_EXEMPLO: &str = r#"{
        "items": [
            {
                "id": {"videoId": "abc123"},
                "snippet": {
                    "title": "Resultado da busca",
                    "channelTitle": "Canal",
                    "publishedAt": "2026-12-10T12:00:00Z",
                    "liveBroadcastContent": "none",
                    "thumbnails": {"high": {"url": "https://exemplo/high.jpg"}}
                }
            },
            {
                "id": {"kind": "youtube#channel"},
                "snippet": {"title": "Canal, não vídeo"}
            }
        ]
    }"#;

    #[test]
    fn interpreta_lista_completa() {
        let videos = interpretar_lista(&serde_json::from_str(LISTA_EXEMPLO).unwrap()).unwrap();

        assert_eq!(videos.len(), 2);
        assert_eq!(videos[0].id, "TR_UpNvqrds");
        assert_eq!(videos[0].canal.as_deref(), Some("Desmascarando"));
        assert_eq!(videos[0].duracao_segundos, Some(916));
        assert_eq!(videos[0].visualizacoes, Some(57_000));
        assert_eq!(
            videos[0].publicado_em.as_deref(),
            Some("2026-12-10T18:19:00Z")
        );
        assert!(!videos[0].ao_vivo);
        assert_eq!(
            videos[0].miniatura.as_deref(),
            Some("https://i.ytimg.com/vi/TR_UpNvqrds/sddefault.jpg")
        );
        assert_eq!(videos[0].url, "https://www.youtube.com/watch?v=TR_UpNvqrds");
    }

    #[test]
    fn detecta_ao_vivo() {
        let videos = interpretar_lista(&serde_json::from_str(LISTA_EXEMPLO).unwrap()).unwrap();
        let ao_vivo = &videos[1];

        assert!(ao_vivo.ao_vivo);
        assert_eq!(ao_vivo.duracao_segundos, None);
    }

    #[test]
    fn interpreta_busca_e_ignora_canais() {
        let videos = interpretar_busca(&serde_json::from_str(BUSCA_EXEMPLO).unwrap()).unwrap();

        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].id, "abc123");
        assert_eq!(videos[0].titulo, "Resultado da busca");
        assert_eq!(videos[0].duracao_segundos, None);
    }

    #[test]
    fn converte_duracao_iso() {
        assert_eq!(duracao_iso8601("PT13M12S"), Some(792));
        assert_eq!(duracao_iso8601("PT2H34M46S"), Some(9_286));
        assert_eq!(duracao_iso8601("P0D"), Some(0));
        assert_eq!(duracao_iso8601("PT0S"), Some(0));
        assert_eq!(duracao_iso8601("P1DT2H"), Some(93_600));
        assert_eq!(duracao_iso8601("PT"), None);
        assert_eq!(duracao_iso8601("13M12S"), None);
        assert_eq!(duracao_iso8601("PT13X"), None);
    }

    #[test]
    fn reconhece_erro_da_api() {
        let valor: Value = serde_json::from_str(
            r#"{"error":{"code":403,"message":"Quota exceeded","errors":[{"reason":"quotaExceeded"}]}}"#,
        )
        .unwrap();

        let erro = erro_da_api(&valor).expect("deveria reconhecer o erro");

        assert!(matches!(
            erro,
            Erro::ApiYouTube { codigo: 403, ref motivo, .. } if motivo == "quotaExceeded"
        ));
    }

    #[test]
    fn sanitiza_identificador() {
        assert_eq!(identificar("abc-_123"), "abc-_123");
        assert_eq!(identificar("../../etc/passwd"), "etcpasswd");
    }
}

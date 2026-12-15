// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::configuracao;
use crate::erro::Erro;
use crate::video::VideoResumo;

fn arquivo(nome: &str) -> PathBuf {
    configuracao::caminho_configuracao()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(nome)
}

pub fn registrar_historico(video: &VideoResumo) -> Result<(), Erro> {
    let caminho = arquivo("historico.json");
    let mut itens = carregar_lista(&caminho);
    itens.retain(|v| v.get("id").and_then(Value::as_str) != Some(video.id.as_str()));
    itens.insert(
        0,
        json!({
            "id": video.id,
            "titulo": video.titulo,
            "canal": video.canal,
            "url": video.url,
            "miniatura": video.miniatura,
        }),
    );
    itens.truncate(200);
    salvar_lista(&caminho, &itens)
}

pub fn carregar_historico() -> Vec<VideoResumo> {
    carregar_lista(&arquivo("historico.json"))
        .into_iter()
        .filter_map(item_para_video)
        .collect()
}

pub fn listar_inscricoes() -> Vec<String> {
    carregar_lista(&arquivo("inscricoes.json"))
        .into_iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect()
}

/// Quantidade máxima de buscas recentes guardadas para o autocomplete.
pub const MAX_BUSCAS: usize = 10;

/// Buscas recentes, da mais nova para a mais antiga.
pub fn carregar_buscas() -> Vec<String> {
    carregar_lista(&arquivo("buscas.json"))
        .into_iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .map(|termo| termo.trim().to_string())
        .filter(|termo| !termo.is_empty())
        .take(MAX_BUSCAS)
        .collect()
}

/// Registra uma busca no histórico local do autocomplete.
///
/// A comparação ignora maiúsculas/minúsculas, então repetir a mesma pesquisa
/// apenas a move para o topo em vez de duplicar.
pub fn registrar_busca(termo: &str) -> Result<(), Erro> {
    let termo = termo.trim();
    if termo.is_empty() || termo.chars().count() > 200 {
        return Ok(());
    }

    let caminho = arquivo("buscas.json");
    let mut itens = carregar_lista(&caminho);
    itens.retain(|v| {
        v.as_str()
            .map(|existente| !existente.eq_ignore_ascii_case(termo))
            .unwrap_or(true)
    });
    itens.insert(0, Value::String(termo.to_string()));
    itens.truncate(MAX_BUSCAS);
    salvar_lista(&caminho, &itens)
}

/// Remove uma busca do histórico local do autocomplete.
pub fn remover_busca(termo: &str) -> Result<(), Erro> {
    let caminho = arquivo("buscas.json");
    let mut itens = carregar_lista(&caminho);
    itens.retain(|v| v.as_str() != Some(termo));
    salvar_lista(&caminho, &itens)
}

pub fn adicionar_inscricao(url: &str) -> Result<(), Erro> {
    let url = url.trim().to_string();
    if url.is_empty() {
        return Ok(());
    }
    let caminho = arquivo("inscricoes.json");
    let mut itens = carregar_lista(&caminho);
    if !itens.iter().any(|v| v.as_str() == Some(url.as_str())) {
        itens.insert(0, Value::String(url));
    }
    salvar_lista(&caminho, &itens)
}

#[allow(dead_code)]
pub fn remover_inscricao(url: &str) -> Result<(), Erro> {
    let caminho = arquivo("inscricoes.json");
    let mut itens = carregar_lista(&caminho);
    itens.retain(|v| v.as_str() != Some(url));
    salvar_lista(&caminho, &itens)
}

pub fn videos_de_inscricoes() -> Result<Vec<VideoResumo>, Erro> {
    let feeds = listar_inscricoes();
    let mut videos = Vec::new();
    for feed in feeds {
        if let Ok(mut itens) = carregar_feed_rss(&feed) {
            videos.append(&mut itens);
        }
    }
    videos.sort_by(|a, b| b.publicado_em.cmp(&a.publicado_em));
    videos.truncate(100);
    Ok(videos)
}

fn carregar_feed_rss(url: &str) -> Result<Vec<VideoResumo>, Erro> {
    let corpo = crate::comando::capturar("curl", &["-fsSL", "--max-time", "15", url])?;
    Ok(parse_atom(&corpo))
}

fn parse_atom(xml: &str) -> Vec<VideoResumo> {
    let mut videos = Vec::new();
    for bloco in xml.split("<entry>").skip(1) {
        let bloco = bloco.split("</entry>").next().unwrap_or(bloco);
        let id = extrair_tag(bloco, "yt:videoId").unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let titulo = extrair_tag(bloco, "title").unwrap_or_else(|| "Sem título".to_string());
        let canal = extrair_tag(bloco, "name");
        let publicado_em = extrair_tag(bloco, "published");
        let url = format!("https://www.youtube.com/watch?v={id}");
        let miniatura = Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));
        videos.push(VideoResumo {
            id: id.clone(),
            titulo,
            canal,
            canal_id: None,
            duracao_segundos: None,
            visualizacoes: None,
            publicado_em,
            ao_vivo: false,
            url,
            miniatura,
            descricao: None,
            curtidas: None,
            contagem_comentarios: None,
            legendas: false,
            hd: false,
            incorporavel: None,
            espectadores_ao_vivo: None,
            restricao_regional: None,
        });
    }
    videos
}

fn extrair_tag(xml: &str, tag: &str) -> Option<String> {
    let abre = format!("<{tag}>");
    let fecha = format!("</{tag}>");
    let inicio = xml.find(&abre)? + abre.len();
    let fim = xml[inicio..].find(&fecha)? + inicio;
    let texto = xml[inicio..fim]
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .trim()
        .to_string();
    if texto.is_empty() {
        None
    } else {
        Some(texto)
    }
}

fn carregar_lista(caminho: &PathBuf) -> Vec<Value> {
    fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default)]
pub struct Preferencias {
    pub volume: Option<f64>,
    pub sponsorblock: Option<bool>,
    pub regiao: Option<String>,
    pub idioma: Option<String>,
    pub autoplay: Option<bool>,
    /// Qualidade preferida (`auto`, `720`, `480`, `360`, `best`).
    pub qualidade: Option<String>,
    /// Velocidade de reprodução (0,25 a 3).
    pub velocidade: Option<f64>,
    /// Repetir o vídeo ao terminar.
    pub repetir: Option<bool>,
    /// Barra lateral recolhida (somente ícones).
    pub barra_lateral_recolhida: Option<bool>,
    /// Intervalo (segundos) dos botões/atalhos de avanço e retrocesso.
    pub pulo_segundos: Option<u32>,
    /// Filtros de busca.
    pub ordem_busca: Option<String>,
    pub duracao_busca: Option<String>,
    pub ao_vivo_busca: Option<bool>,
    pub definicao_busca: Option<String>,
    pub legenda_busca: Option<bool>,
    pub incorporavel_busca: Option<bool>,
    pub periodo_busca: Option<String>,
}

/// Versão do formato de `preferencias.json` (migrações incrementais).
pub const VERSAO_PREFERENCIAS: u64 = 1;

pub fn carregar_preferencias() -> Preferencias {
    let caminho = arquivo("preferencias.json");
    let v = fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or(Value::Null);
    Preferencias {
        volume: v.get("volume").and_then(Value::as_f64),
        sponsorblock: v.get("sponsorblock").and_then(Value::as_bool),
        regiao: v.get("regiao").and_then(Value::as_str).map(str::to_string),
        idioma: v.get("idioma").and_then(Value::as_str).map(str::to_string),
        autoplay: v.get("autoplay").and_then(Value::as_bool),
        qualidade: v
            .get("qualidade")
            .and_then(Value::as_str)
            .map(str::to_string),
        velocidade: v.get("velocidade").and_then(Value::as_f64),
        repetir: v.get("repetir").and_then(Value::as_bool),
        barra_lateral_recolhida: v.get("barra_lateral_recolhida").and_then(Value::as_bool),
        pulo_segundos: v
            .get("pulo_segundos")
            .and_then(Value::as_u64)
            .map(|n| n as u32),
        ordem_busca: v
            .get("ordem_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        duracao_busca: v
            .get("duracao_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        ao_vivo_busca: v.get("ao_vivo_busca").and_then(Value::as_bool),
        definicao_busca: v
            .get("definicao_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        legenda_busca: v.get("legenda_busca").and_then(Value::as_bool),
        incorporavel_busca: v.get("incorporavel_busca").and_then(Value::as_bool),
        periodo_busca: v
            .get("periodo_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

pub fn salvar_preferencias(prefs: &Preferencias) -> Result<(), Erro> {
    let caminho = arquivo("preferencias.json");
    let mut obj = serde_json::Map::new();
    obj.insert("versao".to_string(), json!(VERSAO_PREFERENCIAS));
    if let Some(v) = prefs.volume {
        obj.insert("volume".to_string(), json!(v));
    }
    if let Some(v) = prefs.sponsorblock {
        obj.insert("sponsorblock".to_string(), json!(v));
    }
    if let Some(v) = &prefs.regiao {
        obj.insert("regiao".to_string(), json!(v));
    }
    if let Some(v) = &prefs.idioma {
        obj.insert("idioma".to_string(), json!(v));
    }
    if let Some(v) = prefs.autoplay {
        obj.insert("autoplay".to_string(), json!(v));
    }
    if let Some(v) = &prefs.qualidade {
        obj.insert("qualidade".to_string(), json!(v));
    }
    if let Some(v) = prefs.velocidade {
        obj.insert("velocidade".to_string(), json!(v));
    }
    if let Some(v) = prefs.repetir {
        obj.insert("repetir".to_string(), json!(v));
    }
    if let Some(v) = prefs.barra_lateral_recolhida {
        obj.insert("barra_lateral_recolhida".to_string(), json!(v));
    }
    if let Some(v) = prefs.pulo_segundos {
        obj.insert("pulo_segundos".to_string(), json!(v));
    }
    if let Some(v) = &prefs.ordem_busca {
        obj.insert("ordem_busca".to_string(), json!(v));
    }
    if let Some(v) = &prefs.duracao_busca {
        obj.insert("duracao_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.ao_vivo_busca {
        obj.insert("ao_vivo_busca".to_string(), json!(v));
    }
    if let Some(v) = &prefs.definicao_busca {
        obj.insert("definicao_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.legenda_busca {
        obj.insert("legenda_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.incorporavel_busca {
        obj.insert("incorporavel_busca".to_string(), json!(v));
    }
    if let Some(v) = &prefs.periodo_busca {
        obj.insert("periodo_busca".to_string(), json!(v));
    }
    let corpo =
        serde_json::to_string_pretty(&Value::Object(obj)).map_err(|e| Erro::RespostaInvalida {
            programa: "preferências".to_string(),
            motivo: e.to_string(),
        })?;
    gravar_atomico(&caminho, &corpo, "preferências")
}

fn salvar_lista(caminho: &PathBuf, itens: &[Value]) -> Result<(), Erro> {
    let corpo = serde_json::to_string_pretty(&Value::Array(itens.to_vec())).map_err(|e| {
        Erro::RespostaInvalida {
            programa: "biblioteca".to_string(),
            motivo: e.to_string(),
        }
    })?;
    gravar_atomico(caminho, &corpo, "biblioteca")
}

fn gravar_atomico(caminho: &PathBuf, corpo: &str, contexto: &str) -> Result<(), Erro> {
    if let Some(pai) = caminho.parent() {
        fs::create_dir_all(pai).map_err(|fonte| Erro::Ambiente {
            descricao: format!("criar diretório {}", pai.display()),
            fonte,
        })?;
    }

    let tmp = caminho.with_extension("json.tmp");
    fs::write(&tmp, corpo).map_err(|fonte| Erro::Ambiente {
        descricao: format!("salvar {contexto} ({})", tmp.display()),
        fonte,
    })?;
    fs::rename(&tmp, caminho).map_err(|fonte| Erro::Ambiente {
        descricao: format!("salvar {contexto} ({})", caminho.display()),
        fonte,
    })?;

    // Histórico/inscrições/preferências são dados do usuário: mantém leitura
    // restrita ao dono, como a configuração.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(caminho, fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

fn item_para_video(v: Value) -> Option<VideoResumo> {
    let id = v.get("id")?.as_str()?.to_string();
    let titulo = v.get("titulo")?.as_str()?.to_string();
    let url = v
        .get("url")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| VideoResumo::url_do_id(&id));
    Some(VideoResumo {
        id,
        titulo,
        canal: v.get("canal").and_then(Value::as_str).map(str::to_string),
        canal_id: None,
        duracao_segundos: None,
        visualizacoes: None,
        publicado_em: None,
        ao_vivo: false,
        url,
        miniatura: v
            .get("miniatura")
            .and_then(Value::as_str)
            .map(str::to_string),
        descricao: None,
        curtidas: None,
        contagem_comentarios: None,
        legendas: false,
        hd: false,
        incorporavel: None,
        espectadores_ao_vivo: None,
        restricao_regional: None,
    })
}

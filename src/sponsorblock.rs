// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use serde_json::Value;

use crate::{comando, erro::Erro};

const API: &str = "https://sponsor.ajay.app/api/skipSegments";

/// Categorias puladas por padrão.
const CATEGORIAS_PADRAO: &str = "[\"sponsor\",\"selfpromo\",\"interaction\"]";

/// Um trecho marcado pelo SponsorBlock.
#[derive(Debug, Clone, PartialEq)]
pub struct Segmento {
    pub inicio: f64,
    pub fim: f64,
    pub categoria: String,
}

/// Busca os segmentos a pular para um vídeo.
///
/// Falhas de rede ou resposta inesperada viram erro; o chamador decide se
/// ignora (o vídeo deve tocar mesmo sem SponsorBlock).
pub fn buscar_segmentos(id_video: &str) -> Result<Vec<Segmento>, Erro> {
    let id = id_video.trim();
    if id.is_empty() {
        return Ok(Vec::new());
    }

    let url = format!(
        "{API}?videoID={}&categories={}",
        codificar(id),
        codificar(CATEGORIAS_PADRAO)
    );

    let corpo = comando::capturar("curl", &["-fsSL", "--max-time", "8", &url])?;
    interpretar_segmentos(&corpo)
}

fn interpretar_segmentos(corpo: &str) -> Result<Vec<Segmento>, Erro> {
    let valor: Value = serde_json::from_str(corpo).map_err(|fonte| Erro::RespostaInvalida {
        programa: "SponsorBlock".to_string(),
        motivo: fonte.to_string(),
    })?;

    let itens = valor.as_array().ok_or_else(|| Erro::RespostaInvalida {
        programa: "SponsorBlock".to_string(),
        motivo: "resposta não é uma lista".to_string(),
    })?;

    let mut segmentos = Vec::new();

    for item in itens {
        let categoria = item
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or("sponsor")
            .to_string();
        let Some(trecho) = item.get("segment").and_then(Value::as_array) else {
            continue;
        };
        let inicio = trecho.first().and_then(Value::as_f64);
        let fim = trecho.get(1).and_then(Value::as_f64);

        let (Some(inicio), Some(fim)) = (inicio, fim) else {
            continue;
        };

        if fim > inicio && inicio >= 0.0 {
            segmentos.push(Segmento {
                inicio,
                fim,
                categoria,
            });
        }
    }

    segmentos.sort_by(|a, b| a.inicio.total_cmp(&b.inicio));
    Ok(segmentos)
}

/// Codificação mínima para query string (IDs do YouTube são seguros, mas não custa).
fn codificar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    for b in texto.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                saida.push(b as char);
            }
            b'[' => saida.push_str("%5B"),
            b']' => saida.push_str("%5D"),
            b'"' => saida.push_str("%22"),
            b',' => saida.push_str("%2C"),
            b' ' => saida.push_str("%20"),
            _ => {
                saida.push('%');
                saida.push(nibble(b >> 4));
                saida.push(nibble(b & 0x0f));
            }
        }
    }
    saida
}

fn nibble(v: u8) -> char {
    match v {
        0..=9 => (b'0' + v) as char,
        _ => (b'A' + (v - 10)) as char,
    }
}

fn id_youtube_valido(id: &str) -> bool {
    let len = id.len();
    (6..=20).contains(&len)
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn host_youtube_valido(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "youtu.be"
        || host == "youtube.com"
        || host == "www.youtube.com"
        || host == "m.youtube.com"
        || host == "music.youtube.com"
        || host.ends_with(".youtube.com")
}

fn extrair_id_parametro(consulta: &str) -> Option<String> {
    for par in consulta.split('&') {
        let mut partes = par.splitn(2, '=');
        let chave = partes.next().unwrap_or_default();
        let valor = partes.next().unwrap_or_default();
        if chave == "v" {
            let id: String = valor
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if id_youtube_valido(&id) {
                return Some(id);
            }
        }
    }
    None
}

/// Extrai o ID de vídeo de uma URL do YouTube comum.
pub fn id_de_url(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }

    // ID puro.
    if !url.contains("://") && !url.contains('/') && !url.contains('?') && id_youtube_valido(url) {
        return Some(url.to_string());
    }

    let sem_esquema = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let (autoridade, resto) = sem_esquema.split_once('/')?;
    let host = autoridade.split(':').next().unwrap_or_default();
    if host.is_empty() || !host_youtube_valido(host) {
        return None;
    }

    let resto = resto.trim_start_matches('/');
    let (caminho, consulta) = resto.split_once('?').unwrap_or((resto, ""));
    let caminho = caminho.trim_end_matches('/');

    if host.eq_ignore_ascii_case("youtu.be") {
        let id: String = caminho
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        return id_youtube_valido(&id).then_some(id);
    }

    if caminho == "watch" {
        return extrair_id_parametro(consulta);
    }

    if let Some(id) = caminho
        .strip_prefix("shorts/")
        .or_else(|| caminho.strip_prefix("embed/"))
        .or_else(|| caminho.strip_prefix("live/"))
    {
        let id: String = id
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        return id_youtube_valido(&id).then_some(id);
    }

    None
}

/// Devolve o fim do segmento em que `posicao` caiu, se houver.
pub fn salto_para(posicao: f64, segmentos: &[Segmento]) -> Option<(f64, &Segmento)> {
    for segmento in segmentos {
        if posicao >= segmento.inicio && posicao < segmento.fim - 0.3 {
            return Some((segmento.fim, segmento));
        }
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn extrai_id_de_url() {
        assert_eq!(
            id_de_url("https://www.youtube.com/watch?v=aqz-KE-bpKQ"),
            Some("aqz-KE-bpKQ".to_string())
        );
        assert_eq!(
            id_de_url("https://youtu.be/aqz-KE-bpKQ?t=10"),
            Some("aqz-KE-bpKQ".to_string())
        );
        assert_eq!(id_de_url("aqz-KE-bpKQ"), Some("aqz-KE-bpKQ".to_string()));
        assert_eq!(
            id_de_url("https://www.youtube.com/shorts/aqz-KE-bpKQ"),
            Some("aqz-KE-bpKQ".to_string())
        );
        assert_eq!(id_de_url(""), None);
    }

    #[test]
    fn rejeita_urls_nao_youtube_para_sponsorblock() {
        assert_eq!(id_de_url("https://example.com/watch?v=abc123"), None);
        assert_eq!(
            id_de_url("https://youtube.com.example.org/watch?v=abc123"),
            None
        );
        assert_eq!(id_de_url("https://example.com/path?v=abc123def"), None);
    }

    #[test]
    fn interpreta_resposta() {
        let corpo = r#"[
          {"category":"sponsor","segment":[10.0,20.0]},
          {"category":"selfpromo","segment":[30.5,45.0]}
        ]"#;
        let segmentos = interpretar_segmentos(corpo).unwrap();
        assert_eq!(segmentos.len(), 2);
        assert_eq!(segmentos[0].inicio, 10.0);
        assert_eq!(segmentos[0].fim, 20.0);
        assert_eq!(segmentos[1].categoria, "selfpromo");
    }

    #[test]
    fn calcula_salto() {
        let segmentos = vec![
            Segmento {
                inicio: 10.0,
                fim: 20.0,
                categoria: "sponsor".to_string(),
            },
            Segmento {
                inicio: 30.0,
                fim: 40.0,
                categoria: "sponsor".to_string(),
            },
        ];
        assert_eq!(salto_para(5.0, &segmentos).map(|s| s.0), None);
        assert_eq!(salto_para(15.0, &segmentos).map(|s| s.0), Some(20.0));
        assert_eq!(salto_para(35.0, &segmentos).map(|s| s.0), Some(40.0));
        assert_eq!(salto_para(20.0, &segmentos).map(|s| s.0), None);
    }
}

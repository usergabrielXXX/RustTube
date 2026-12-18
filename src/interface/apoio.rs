// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use crate::video::VideoResumo;
use crate::{biblioteca, formato};

#[allow(dead_code)]
pub(super) fn colunas_para_largura(largura: i32) -> usize {
    match largura {
        0..=699 => 1,
        700..=1099 => 2,
        1100..=1599 => 3,
        _ => 4,
    }
}

/// Escapa texto para markup Pango e destaca a primeira ocorrência do termo.
pub(super) fn realcar_termo(texto: &str, termo: &str) -> String {
    let escapar = |valor: &str| {
        valor
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let termo = termo.trim();
    if termo.is_empty() {
        return escapar(texto);
    }

    let minusculo = texto.to_lowercase();
    let termo_minusculo = termo.to_lowercase();
    if termo_minusculo.is_empty() || minusculo.len() != texto.len() {
        return escapar(texto);
    }

    let mut saida = String::new();
    let mut cursor = 0;
    while cursor < texto.len() {
        let Some(resto) = minusculo.get(cursor..) else {
            break;
        };
        let Some(encontrado) = resto.find(&termo_minusculo) else {
            break;
        };
        let inicio = cursor + encontrado;
        let fim = inicio + termo_minusculo.len();
        if !texto.is_char_boundary(inicio) || !texto.is_char_boundary(fim) {
            break;
        }
        if texto[inicio..fim].to_lowercase() != termo_minusculo {
            break;
        }
        saida.push_str(&escapar(&texto[cursor..inicio]));
        saida.push_str("<span weight=\"semibold\" foreground=\"#FF8A65\">");
        saida.push_str(&escapar(&texto[inicio..fim]));
        saida.push_str("</span>");
        cursor = fim;
    }
    saida.push_str(&escapar(&texto[cursor..]));
    saida
}

/// Versão em HTML simples aceita por `Text.StyledText` do Qt.
pub(super) fn realcar_html(texto: &str, termo: &str) -> String {
    realcar_termo(texto, termo).replace(
        "<span weight=\"semibold\" foreground=\"#FF8A65\">",
        "<span style=\"font-weight:600; color:#FF8A65\">",
    )
}

pub(super) fn extrair_handle(termo: &str) -> Option<String> {
    let termo = termo.trim();
    if termo.is_empty() {
        return None;
    }
    if termo.starts_with('@') {
        let handle = termo
            .trim_start_matches('@')
            .split(&['/', '?', '&', ' '][..])
            .next()
            .unwrap_or("")
            .trim();
        if !handle.is_empty() {
            return Some(format!("@{handle}"));
        }
        return None;
    }

    let marcador = "youtube.com/@";
    let pos = termo.find(marcador)?;
    let resto = &termo[pos + marcador.len()..];
    let handle = resto
        .split(&['/', '?', '&', ' '][..])
        .next()
        .unwrap_or("")
        .trim();
    if handle.is_empty() {
        None
    } else {
        Some(format!("@{handle}"))
    }
}

pub(super) fn publicado_apos(periodo: &str) -> Option<String> {
    let horas: u64 = match periodo {
        "hour" => 1,
        "day" => 24,
        "week" => 24 * 7,
        "month" => 24 * 30,
        _ => return None,
    };
    let agora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    let alvo = agora.saturating_sub(horas * 3600);
    Some(formatar_utc(alvo))
}

fn formatar_utc(segundos: u64) -> String {
    let dias = (segundos / 86_400) as i64;
    let resto = segundos % 86_400;
    let hora = resto / 3600;
    let minuto = (resto % 3600) / 60;
    let segundo = resto % 60;
    let (ano, mes, dia) = civil_de_dias(dias);
    format!("{ano:04}-{mes:02}-{dia:02}T{hora:02}:{minuto:02}:{segundo:02}Z")
}

fn civil_de_dias(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let ano = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    (ano + i64::from(mes <= 2), mes as u32, dia as u32)
}

pub(super) fn extrair_parametro_url(texto: &str, nome: &str) -> Option<String> {
    let texto = texto.trim();
    let consulta = texto.split_once('?').map(|(_, q)| q).unwrap_or(texto);
    for par in consulta.split('&') {
        let mut partes = par.splitn(2, '=');
        let chave = partes.next().unwrap_or_default();
        let valor = partes.next().unwrap_or_default();
        if chave == nome && !valor.is_empty() {
            return Some(valor.to_string());
        }
    }
    if nome == "list"
        && (texto.starts_with("PL")
            || texto.starts_with("UU")
            || texto.starts_with("OL")
            || texto.starts_with("RD")
            || texto.starts_with("LL")
            || texto.starts_with("FL"))
        && !texto.contains(' ')
    {
        return Some(texto.to_string());
    }
    None
}

pub(super) fn inicial(canal: &str) -> String {
    canal
        .trim()
        .chars()
        .next()
        .map(|caractere| caractere.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_string())
}

pub(super) fn classe_avatar(indice: usize) -> &'static str {
    const CLASSES: [&str; 6] = [
        "avatar-1", "avatar-2", "avatar-3", "avatar-4", "avatar-5", "avatar-6",
    ];
    CLASSES[indice % CLASSES.len()]
}

pub(super) fn partes_meta(video: &VideoResumo) -> Vec<String> {
    let mut partes = Vec::new();
    if let Some(visualizacoes) = video.visualizacoes {
        partes.push(formato::visualizacoes_compactas(Some(visualizacoes)));
    }
    if let Some(publicado) = video
        .publicado_em
        .as_deref()
        .and_then(formato::tempo_relativo)
    {
        partes.push(publicado);
    }
    if let Some(espectadores) = video.espectadores_ao_vivo {
        partes.push(format!(
            "{} assistindo",
            formato::numero_compacto(espectadores)
        ));
    }
    if let Some(comentarios) = video.contagem_comentarios {
        partes.push(format!(
            "{} comentários",
            formato::numero_compacto(comentarios)
        ));
    }
    partes
}

pub(super) fn buscas_compativeis(termo: &str) -> Vec<String> {
    let prefixo = termo.trim().to_lowercase();
    if prefixo.is_empty() {
        return biblioteca::carregar_buscas();
    }
    biblioteca::carregar_buscas()
        .into_iter()
        .filter(|busca| busca.to_lowercase().starts_with(&prefixo))
        .collect()
}

#[cfg(test)]
mod testes {
    use super::{
        colunas_para_largura, extrair_handle, publicado_apos, realcar_html, realcar_termo,
    };

    #[test]
    fn colunas_por_largura() {
        assert_eq!(colunas_para_largura(500), 1);
        assert_eq!(colunas_para_largura(800), 2);
        assert_eq!(colunas_para_largura(1280), 3);
        assert_eq!(colunas_para_largura(1920), 4);
    }

    #[test]
    fn destaca_ocorrencia_ignorando_caixa() {
        let markup = realcar_termo("Rust e Qt", "qt");
        assert!(markup.contains("<span weight=\"semibold\" foreground=\"#FF8A65\">Qt</span>"));
        assert!(markup.starts_with("Rust e "));
        let html = realcar_html("Rust e Qt", "qt");
        assert!(html.contains("<span style=\"font-weight:600; color:#FF8A65\">Qt</span>"));
        assert!(html.starts_with("Rust e "));
    }

    #[test]
    fn escapa_markup_do_texto() {
        let markup = realcar_termo("A & B <C>", "b");
        assert!(markup.starts_with("A &amp; "));
        assert!(markup.contains("<span weight=\"semibold\" foreground=\"#FF8A65\">B</span>"));
        assert!(markup.ends_with(" &lt;C&gt;"));
    }

    #[test]
    fn termo_vazio_apenas_escapa() {
        assert_eq!(realcar_termo("A & B", ""), "A &amp; B");
    }

    #[test]
    fn extrai_handle_de_texto_e_url() {
        assert_eq!(extrair_handle("@Canal").as_deref(), Some("@Canal"));
        assert_eq!(
            extrair_handle("https://www.youtube.com/@Canal/videos").as_deref(),
            Some("@Canal")
        );
        assert_eq!(extrair_handle("sem handle"), None);
    }

    #[test]
    fn publicado_apos_reconhece_periodos() {
        assert!(publicado_apos("any").is_none());
        assert!(publicado_apos("desconhecido").is_none());
        let hora = publicado_apos("hour").unwrap();
        assert!(hora.contains('T'));
        assert!(publicado_apos("day").is_some());
        assert!(publicado_apos("week").is_some());
        assert!(publicado_apos("month").is_some());
    }
}

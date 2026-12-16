// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::time::{SystemTime, UNIX_EPOCH};

/// Formata a duração em segundos como `m:ss` ou `h:mm:ss`.
pub fn duracao(segundos: Option<u64>) -> String {
    match segundos {
        None => "duração desconhecida".to_string(),
        Some(total) => {
            let horas = total / 3600;
            let minutos = (total % 3600) / 60;
            let segundos = total % 60;

            if horas > 0 {
                format!("{horas}:{minutos:02}:{segundos:02}")
            } else {
                format!("{minutos}:{segundos:02}")
            }
        }
    }
}

/// Formata a contagem de visualizações com separador de milhares.
pub fn visualizacoes(total: Option<u64>) -> String {
    match total {
        None => "visualizações desconhecidas".to_string(),
        Some(1) => "1 visualização".to_string(),
        Some(valor) => format!("{} visualizações", agrupar_milhares(valor)),
    }
}

fn agrupar_milhares(valor: u64) -> String {
    let digitos: Vec<char> = valor.to_string().chars().rev().collect();
    let mut blocos: Vec<String> = digitos
        .chunks(3)
        .map(|bloco| bloco.iter().rev().collect())
        .collect();

    blocos.reverse();
    blocos.join(".")
}

/// Versão curta usada nos cartões: `628 mil visualizações`, `1,2 mi de
/// visualizações`.
pub fn visualizacoes_compactas(total: Option<u64>) -> String {
    match total {
        None => "visualizações desconhecidas".to_string(),
        Some(0) => "nenhuma visualização".to_string(),
        Some(1) => "1 visualização".to_string(),
        Some(valor) if valor < 1_000 => format!("{valor} visualizações"),
        Some(valor) if valor < 999_500 => {
            format!("{} mil visualizações", compacto(valor, 1_000))
        }
        Some(valor) => format!("{} mi de visualizações", compacto(valor, 1_000_000)),
    }
}

fn compacto(valor: u64, divisor: u64) -> String {
    let numero = valor as f64 / divisor as f64;

    if numero >= 10.0 {
        format!("{numero:.0}")
    } else {
        format!("{numero:.1}")
            .trim_end_matches(".0")
            .replace('.', ",")
    }
}

pub fn numero_compacto(valor: u64) -> String {
    match valor {
        0..=999 => valor.to_string(),
        1_000..=999_499 => format!("{} mil", compacto(valor, 1_000)),
        _ => format!("{} mi", compacto(valor, 1_000_000)),
    }
}

/// Formata a contagem de curtidas (`4,9 mil curtidas`).
pub fn curtidas(total: u64) -> String {
    match total {
        0 => "nenhuma curtida".to_string(),
        1 => "1 curtida".to_string(),
        valor if valor < 1_000 => format!("{valor} curtidas"),
        valor if valor < 999_500 => format!("{} mil curtidas", compacto(valor, 1_000)),
        valor => format!("{} mi de curtidas", compacto(valor, 1_000_000)),
    }
}

/// Formata a contagem de comentários (`766 comentários`).
pub fn comentarios(total: u64) -> String {
    match total {
        0 => "nenhum comentário".to_string(),
        1 => "1 comentário".to_string(),
        valor if valor < 1_000 => format!("{valor} comentários"),
        valor if valor < 999_500 => format!("{} mil comentários", compacto(valor, 1_000)),
        valor => format!("{} mi de comentários", compacto(valor, 1_000_000)),
    }
}

/// Formata a contagem de inscritos de um canal (`1,2 mi de inscritos`).
pub fn inscritos(total: Option<u64>) -> String {
    match total {
        None => "inscritos desconhecidos".to_string(),
        Some(0) => "sem inscritos".to_string(),
        Some(1) => "1 inscrito".to_string(),
        Some(valor) if valor < 1_000 => format!("{valor} inscritos"),
        Some(valor) if valor < 999_500 => format!("{} mil inscritos", compacto(valor, 1_000)),
        Some(valor) => format!("{} mi de inscritos", compacto(valor, 1_000_000)),
    }
}

/// Converte uma data RFC 3339 do YouTube em texto relativo (`há 5 h`).
pub fn tempo_relativo(data: &str) -> Option<String> {
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    tempo_relativo_em(data, agora)
}

fn tempo_relativo_em(data: &str, agora: i64) -> Option<String> {
    let instante = segundos_rfc3339(data)?;
    let diferenca = agora - instante;

    if diferenca < 60 {
        return Some("agora".to_string());
    }

    if diferenca < 3_600 {
        return Some(format!("há {} min", diferenca / 60));
    }

    if diferenca < 86_400 {
        return Some(format!("há {} h", diferenca / 3_600));
    }

    let dias = diferenca / 86_400;

    if dias < 30 {
        return Some(if dias == 1 {
            "há 1 dia".to_string()
        } else {
            format!("há {dias} dias")
        });
    }

    let meses = dias / 30;

    if meses < 12 {
        return Some(if meses == 1 {
            "há 1 mês".to_string()
        } else {
            format!("há {meses} meses")
        });
    }

    let anos = dias / 365;

    Some(if anos <= 1 {
        "há 1 ano".to_string()
    } else {
        format!("há {anos} anos")
    })
}

/// Converte `AAA-MM-DDTHH:MM:SSZ` em segundos desde a época Unix.
///
/// A API do YouTube sempre devolve UTC com `Z`, então o fuso é ignorado.
fn segundos_rfc3339(texto: &str) -> Option<i64> {
    let bytes = texto.as_bytes();

    if bytes.len() < 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }

    let ano: i64 = texto.get(0..4)?.parse().ok()?;
    let mes: i64 = texto.get(5..7)?.parse().ok()?;
    let dia: i64 = texto.get(8..10)?.parse().ok()?;
    let hora: i64 = texto.get(11..13)?.parse().ok()?;
    let minuto: i64 = texto.get(14..16)?.parse().ok()?;
    let segundo: i64 = texto.get(17..19)?.parse().ok()?;

    if !(1..=12).contains(&mes)
        || !(1..=31).contains(&dia)
        || hora > 23
        || minuto > 59
        || segundo > 60
    {
        return None;
    }

    let dias = dias_desde_epoca(ano, mes, dia);
    Some(dias * 86_400 + hora * 3_600 + minuto * 60 + segundo)
}

/// Algoritmo de Howard Hinnant para contar dias desde 1970-01-01.
fn dias_desde_epoca(ano: i64, mes: i64, dia: i64) -> i64 {
    let ano = if mes <= 2 { ano - 1 } else { ano };
    let era = if ano >= 0 { ano } else { ano - 399 } / 400;
    let ano_era = ano - era * 400;
    let mes_ajustado = (mes + 9) % 12;
    let dia_do_ano = (153 * mes_ajustado + 2) / 5 + dia - 1;
    let dia_era = ano_era * 365 + ano_era / 4 - ano_era / 100 + dia_do_ano;

    era * 146_097 + dia_era - 719_468
}

/// Extrai capítulos/timestamps de uma descrição (`0:00 Intro`).
pub fn capitulos_da_descricao(texto: &str) -> Vec<(f64, String)> {
    let mut capitulos = Vec::new();
    for linha in texto.lines() {
        let linha = linha.trim();
        if linha.is_empty() {
            continue;
        }
        // Aceita "0:00 Título", "[0:00] Título", "(0:00) Título".
        let mut partes = linha.splitn(2, char::is_whitespace);
        let primeiro = partes
            .next()
            .unwrap_or("")
            .trim_matches(|c| c == '[' || c == ']' || c == '(' || c == ')');
        let resto = partes.next().unwrap_or("").trim();
        let segundos = parse_timestamp(primeiro);
        let (segundos, titulo) = if let Some(s) = segundos {
            (s, resto.to_string())
        } else {
            // Formato "Título 0:00" é menos comum; tenta último token.
            let mut pedacos: Vec<&str> = linha.rsplitn(2, char::is_whitespace).collect();
            if pedacos.len() == 2 {
                let possivel =
                    pedacos[0].trim_matches(|c| c == '[' || c == ']' || c == '(' || c == ')');
                if let Some(s) = parse_timestamp(possivel) {
                    pedacos.reverse();
                    (s, pedacos[0].trim().to_string())
                } else {
                    continue;
                }
            } else {
                continue;
            }
        };
        if titulo.is_empty() {
            continue;
        }
        capitulos.push((segundos, titulo));
    }
    // Só considera capítulos se houver pelo menos 2 e o primeiro começar perto de 0.
    if capitulos.len() < 2 {
        return Vec::new();
    }
    if capitulos[0].0 > 10.0 {
        // Alguns textos têm timestamps soltos; exige início no começo.
        return Vec::new();
    }
    capitulos
}

fn parse_timestamp(texto: &str) -> Option<f64> {
    let partes: Vec<&str> = texto.split(':').collect();
    let (h, m, s): (u64, u64, u64) = match partes.as_slice() {
        [m, s] => (0, m.parse().ok()?, s.parse().ok()?),
        [h, m, s] => (h.parse().ok()?, m.parse().ok()?, s.parse().ok()?),
        _ => return None,
    };
    if m >= 60 || s >= 60 {
        return None;
    }
    Some((h * 3600 + m * 60 + s) as f64)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn formata_duracao_curta() {
        assert_eq!(duracao(Some(35)), "0:35");
        assert_eq!(duracao(Some(635)), "10:35");
    }

    #[test]
    fn formata_duracao_longa() {
        assert_eq!(duracao(Some(3600)), "1:00:00");
        assert_eq!(duracao(Some(3725)), "1:02:05");
    }

    #[test]
    fn duracao_ausente() {
        assert_eq!(duracao(None), "duração desconhecida");
    }

    #[test]
    fn formata_visualizacoes() {
        assert_eq!(visualizacoes(Some(1)), "1 visualização");
        assert_eq!(visualizacoes(Some(999)), "999 visualizações");
        assert_eq!(visualizacoes(Some(1000)), "1.000 visualizações");
        assert_eq!(visualizacoes(Some(23_674_965)), "23.674.965 visualizações");
        assert_eq!(visualizacoes(None), "visualizações desconhecidas");
    }

    #[test]
    fn formata_visualizacoes_compactas() {
        assert_eq!(visualizacoes_compactas(Some(0)), "nenhuma visualização");
        assert_eq!(visualizacoes_compactas(Some(1)), "1 visualização");
        assert_eq!(visualizacoes_compactas(Some(999)), "999 visualizações");
        assert_eq!(
            visualizacoes_compactas(Some(1_200)),
            "1,2 mil visualizações"
        );
        assert_eq!(
            visualizacoes_compactas(Some(628_000)),
            "628 mil visualizações"
        );
        assert_eq!(
            visualizacoes_compactas(Some(1_234_567)),
            "1,2 mi de visualizações"
        );
        assert_eq!(
            visualizacoes_compactas(Some(23_674_965)),
            "24 mi de visualizações"
        );
    }

    #[test]
    fn formata_curtidas_e_comentarios() {
        assert_eq!(curtidas(0), "nenhuma curtida");
        assert_eq!(curtidas(1), "1 curtida");
        assert_eq!(curtidas(766), "766 curtidas");
        assert_eq!(curtidas(4_900), "4,9 mil curtidas");
        assert_eq!(curtidas(628_000), "628 mil curtidas");
        assert_eq!(curtidas(1_234_567), "1,2 mi de curtidas");
        assert_eq!(comentarios(0), "nenhum comentário");
        assert_eq!(comentarios(1), "1 comentário");
        assert_eq!(comentarios(766), "766 comentários");
        assert_eq!(comentarios(12_000), "12 mil comentários");
        assert_eq!(comentarios(1_200_000), "1,2 mi de comentários");
    }

    #[test]
    fn formata_numero_compacto() {
        assert_eq!(numero_compacto(0), "0");
        assert_eq!(numero_compacto(999), "999");
        assert_eq!(numero_compacto(1_200), "1,2 mil");
        assert_eq!(numero_compacto(842_000), "842 mil");
        assert_eq!(numero_compacto(1_234_567), "1,2 mi");
    }

    #[test]
    fn converte_data_para_epoca() {
        assert_eq!(segundos_rfc3339("1970-01-01T00:00:00Z"), Some(0));
        assert!(segundos_rfc3339("2026-12-10T18:19:00Z").unwrap() > 0);
        assert_eq!(segundos_rfc3339("data inválida"), None);
        assert_eq!(segundos_rfc3339("2026-13-40T99:00:00Z"), None);
    }

    #[test]
    fn formata_tempo_relativo() {
        let agora = segundos_rfc3339("2026-12-11T03:00:00Z").unwrap();

        assert_eq!(
            tempo_relativo_em("2026-12-11T02:30:00Z", agora).as_deref(),
            Some("há 30 min")
        );
        assert_eq!(
            tempo_relativo_em("2026-12-10T22:00:00Z", agora).as_deref(),
            Some("há 5 h")
        );
        assert_eq!(
            tempo_relativo_em("2026-12-09T03:00:00Z", agora).as_deref(),
            Some("há 2 dias")
        );
        assert_eq!(
            tempo_relativo_em("2026-11-01T03:00:00Z", agora).as_deref(),
            Some("há 1 mês")
        );
        assert_eq!(
            tempo_relativo_em("2024-12-11T03:00:00Z", agora).as_deref(),
            Some("há 2 anos")
        );
        assert_eq!(
            tempo_relativo_em("2026-12-11T03:00:30Z", agora).as_deref(),
            Some("agora")
        );
    }

    #[test]
    fn extrai_capitulos_da_descricao() {
        let texto = "Intro\n0:00 Começo\n1:30 Meio\n10:05 Fim\n";
        let caps = capitulos_da_descricao(texto);
        assert_eq!(caps.len(), 3);
        assert_eq!(caps[0], (0.0, "Começo".to_string()));
        assert_eq!(caps[1], (90.0, "Meio".to_string()));
        assert_eq!(caps[2], (605.0, "Fim".to_string()));
    }
}

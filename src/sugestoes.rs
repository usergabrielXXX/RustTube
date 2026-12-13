// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

//! Sugestões de pesquisa do YouTube.
//!
//! Usa o endpoint público de autocomplete (o mesmo do site, não a Data API).
//! Não é uma API oficial: qualquer falha deve ser tratada pelo chamador como
//! "sem sugestões", caindo para as buscas recentes salvas localmente.

use serde_json::Value;

use crate::{comando, erro::Erro};

const URL_SUGESTOES: &str = "https://suggestqueries.google.com/complete/search";
const MAX_SUGESTOES: usize = 10;

/// Limite de linhas exibidas no dropdown (recentes + remotas).
pub const LIMITE_EXIBICAO: usize = 10;

/// Busca sugestões para `termo`.
///
/// O endpoint devolve `["consulta", ["sugestão 1", ...], ...]`. O parser
/// ignora entradas estranhas, remove duplicatas (sem diferenciar maiúsculas)
/// e limita o resultado a 10 itens.
pub fn buscar(termo: &str) -> Result<Vec<String>, Erro> {
    let termo = termo.trim();
    if termo.is_empty() {
        return Ok(Vec::new());
    }

    let parametro = format!("q={termo}");
    let saida = comando::capturar(
        "curl",
        &[
            "-fsS",
            "--max-time",
            "5",
            "--get",
            "--data-urlencode",
            "client=firefox",
            "--data-urlencode",
            "ds=yt",
            "--data-urlencode",
            parametro.as_str(),
            URL_SUGESTOES,
        ],
    )?;

    interpretar(&saida)
}

fn interpretar(texto: &str) -> Result<Vec<String>, Erro> {
    let valor: Value = serde_json::from_str(texto).map_err(|erro| Erro::RespostaInvalida {
        programa: "sugestões do YouTube".to_string(),
        motivo: erro.to_string(),
    })?;

    let lista = valor
        .get(1)
        .and_then(Value::as_array)
        .ok_or_else(|| Erro::RespostaInvalida {
            programa: "sugestões do YouTube".to_string(),
            motivo: "resposta sem a lista de sugestões".to_string(),
        })?;

    let mut vistas: Vec<String> = Vec::new();
    let mut sugestoes = Vec::new();

    for item in lista {
        let Some(texto) = item.as_str() else {
            continue;
        };
        let texto = texto.trim();
        if texto.is_empty() {
            continue;
        }

        let chave = texto.to_lowercase();
        if vistas.contains(&chave) {
            continue;
        }
        vistas.push(chave);
        sugestoes.push(texto.to_string());

        if sugestoes.len() >= MAX_SUGESTOES {
            break;
        }
    }

    Ok(sugestoes)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn interpreta_resposta_do_youtube() {
        let bruto = r#"["linux",["linux","linux mint","linux para jogos"],[],{"x":1}]"#;
        let sugestoes = interpretar(bruto).expect("JSON válido");
        assert_eq!(
            sugestoes,
            vec!["linux", "linux mint", "linux para jogos"]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn remove_duplicatas_e_limita() {
        let itens: Vec<String> = (0..20).map(|i| format!("\"sugestao {i}\"")).collect();
        let bruto = format!("[\"x\",[{},\"SUGESTAO 0\"],[],{{}}]", itens.join(","));
        let sugestoes = interpretar(&bruto).expect("JSON válido");
        assert_eq!(sugestoes.len(), MAX_SUGESTOES);
        assert_eq!(sugestoes[0], "sugestao 0");
    }

    #[test]
    fn ignora_entradas_invalidas() {
        let bruto = r#"["x",[null,1,"ok","  ",["lista"],"outra"],[],{}]"#;
        let sugestoes = interpretar(bruto).expect("JSON válido");
        assert_eq!(sugestoes, vec!["ok".to_string(), "outra".to_string()]);
    }

    #[test]
    fn rejeita_json_fora_do_formato() {
        assert!(interpretar("não é json").is_err());
        assert!(interpretar(r#"{"consulta":"x"}"#).is_err());
        assert!(interpretar(r#"["x","sem lista"]"#).is_err());
    }
}

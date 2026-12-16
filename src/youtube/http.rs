// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

/// Executa uma chamada à API e devolve o JSON já validado.
///
/// A chave vai por cabeçalho, escrito na entrada padrão do `curl`, para não
/// aparecer na lista de processos nem em URLs.
pub(crate) fn requisitar(recurso: &str, parametros: &[(&str, &str)]) -> Result<Value, Erro> {
    let chave = configuracao::chave_youtube().ok_or(Erro::ChaveApiAusente)?;
    let url = format!("{BASE_API}/{recurso}");

    let mut argumentos: Vec<String> = vec![
        "--silent".to_string(),
        "--show-error".to_string(),
        "--fail-with-body".to_string(),
        "--compressed".to_string(),
        "--proto".to_string(),
        "=https".to_string(),
        "--proto-redir".to_string(),
        "=https".to_string(),
        "--connect-timeout".to_string(),
        "10".to_string(),
        "--max-time".to_string(),
        "25".to_string(),
        "--max-filesize".to_string(),
        comando::LIMITE_SAIDA_REDE.to_string(),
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
    let saida = comando::capturar_com_entrada_limitado(
        "curl",
        &referencias,
        &cabecalhos,
        comando::LIMITE_SAIDA_REDE,
    )?;

    let valor: Value = serde_json::from_str(&saida).map_err(|fonte| Erro::RespostaInvalida {
        programa: "API do YouTube".to_string(),
        motivo: format!("JSON inválido: {fonte}"),
    })?;

    if let Some(erro) = erro_da_api(&valor) {
        return Err(erro);
    }

    match recurso {
        "search" => {
            CONTADOR_BUSCAS.fetch_add(1, Ordering::Relaxed);
        }
        "videos" => {
            // `videos.list` é usado tanto para detalhes quanto para tendências.
            // Aproximação: presença de `id` indica detalhes.
            let detalhes = parametros.iter().any(|(n, _)| *n == "id");
            if detalhes {
                CONTADOR_DETALHES.fetch_add(1, Ordering::Relaxed);
            } else {
                CONTADOR_LISTAGENS.fetch_add(1, Ordering::Relaxed);
            }
        }
        _ => {
            CONTADOR_LISTAGENS.fetch_add(1, Ordering::Relaxed);
        }
    }

    Ok(valor)
}

pub(crate) fn erro_da_api(valor: &Value) -> Option<Erro> {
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

pub(crate) fn texto(valor: &Value, chave: &str) -> Option<String> {
    valor
        .get(chave)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|texto| !texto.is_empty())
        .map(str::to_string)
}

pub(crate) fn texto_opcional(valor: &Value, chave: &str) -> Option<String> {
    valor
        .get(chave)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

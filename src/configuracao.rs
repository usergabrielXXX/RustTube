// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

/// Variável de ambiente que tem prioridade sobre o arquivo de configuração.
pub const VARIAVEL_CHAVE: &str = "RUSTTUBE_YOUTUBE_API_KEY";

/// Caminho do arquivo de configuração, seguindo o padrão XDG.
///
/// Fica fora do repositório de propósito: a chave da API não deve ser
/// versionada. O arquivo é criado à mão e deve ter permissão `600`.
pub fn caminho_configuracao() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|diretorio| !diretorio.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|diretorio| !diretorio.trim().is_empty())
                .map(|diretorio| PathBuf::from(diretorio).join(".config"))
        })
        .unwrap_or_else(std::env::temp_dir);

    base.join("rusttube").join("config.json")
}

/// Devolve a chave da API do YouTube, se estiver configurada.
///
/// A variável de ambiente vence o arquivo. Uma chave vazia é tratada como
/// ausente, para não gerar requisições inúteis.
pub fn chave_youtube() -> Option<String> {
    if let Ok(chave) = std::env::var(VARIAVEL_CHAVE) {
        if let Some(chave) = normalizar_chave(&chave) {
            return Some(chave);
        }
    }

    let texto = fs::read_to_string(caminho_configuracao()).ok()?;
    interpretar_chave(&texto)
}

/// Indica se há chave configurada, sem revelá-la.
pub fn tem_chave_youtube() -> bool {
    chave_youtube().is_some()
}

/// Extrai `youtube_api_key` de um JSON de configuração.
fn interpretar_chave(texto: &str) -> Option<String> {
    let configuracao: Value = serde_json::from_str(texto).ok()?;
    let chave = configuracao.get("youtube_api_key")?.as_str()?;
    normalizar_chave(chave)
}

fn normalizar_chave(chave: &str) -> Option<String> {
    let chave = chave.trim();
    if chave.is_empty() {
        None
    } else {
        Some(chave.to_string())
    }
}

/// Opções extras repassadas ao yt-dlp pelo mpv (`--ytdl-raw-options`).
///
/// Exemplo no config.json:
/// { "ytdlp_raw_options": "cookies-from-browser=firefox" }
pub fn exigir_assinatura_atualizacao() -> bool {
    std::env::var("RUSTTUBE_REQUIRE_SIGNATURE")
        .ok()
        .map(|v| {
            matches!(
                v.trim().to_lowercase().as_str(),
                "1" | "true" | "yes" | "sim"
            )
        })
        .unwrap_or(false)
}

pub fn ytdlp_raw_options() -> Option<String> {
    if let Ok(valor) = std::env::var("RUSTTUBE_YTDLP_RAW_OPTIONS") {
        let valor = valor.trim();
        if !valor.is_empty() {
            return validar_ytdlp_raw_options(valor).ok();
        }
    }

    let texto = fs::read_to_string(caminho_configuracao()).ok()?;
    let configuracao: Value = serde_json::from_str(&texto).ok()?;
    let valor = configuracao.get("ytdlp_raw_options")?.as_str()?;
    let valor = valor.trim();
    if valor.is_empty() {
        None
    } else {
        validar_ytdlp_raw_options(valor).ok()
    }
}

pub fn ytdlp_raw_options_status() -> String {
    let valor = std::env::var("RUSTTUBE_YTDLP_RAW_OPTIONS")
        .ok()
        .or_else(|| {
            let texto = fs::read_to_string(caminho_configuracao()).ok()?;
            let configuracao: Value = serde_json::from_str(&texto).ok()?;
            configuracao
                .get("ytdlp_raw_options")?
                .as_str()
                .map(str::to_string)
        });

    match valor {
        None => "não configuradas".to_string(),
        Some(v) if v.trim().is_empty() => "não configuradas".to_string(),
        Some(v) => match validar_ytdlp_raw_options(v.trim()) {
            Ok(_) => "configuradas (valor oculto)".to_string(),
            Err(e) => format!("inválidas ({e})"),
        },
    }
}

fn validar_ytdlp_raw_options(valor: &str) -> Result<String, String> {
    if valor.contains('\n') || valor.contains('\r') {
        return Err("não pode conter quebra de linha".to_string());
    }
    if valor.len() > 500 {
        return Err("valor muito longo".to_string());
    }
    Ok(valor.to_string())
}

/// Verifica se o arquivo de configuração está legível só pelo dono.
///
/// Usado pelo diagnóstico; não impede o funcionamento, apenas avisa.
#[cfg(unix)]
pub fn permissao_restrita() -> Option<bool> {
    use std::os::unix::fs::PermissionsExt;

    let metadados = fs::metadata(caminho_configuracao()).ok()?;
    Some(metadados.permissions().mode() & 0o077 == 0)
}

#[cfg(not(unix))]
pub fn permissao_restrita() -> Option<bool> {
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_chave_do_json() {
        let texto = r#"{"youtube_api_key":"  chave-de-teste  "}"#;
        assert_eq!(interpretar_chave(texto).as_deref(), Some("chave-de-teste"));
    }

    #[test]
    fn ignora_chave_vazia() {
        assert_eq!(interpretar_chave(r#"{"youtube_api_key":"   "}"#), None);
        assert_eq!(interpretar_chave(r#"{"outra":"valor"}"#), None);
    }

    #[test]
    fn ignora_json_invalido() {
        assert_eq!(interpretar_chave("não é json"), None);
    }
}

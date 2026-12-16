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
/// Modo avançado: definido pelo usuário local (config/env) e repassado ao yt-dlp.
/// Não é validado como "seguro" além de formato básico; use apenas opções
/// confiáveis.
///
/// Formato: lista separada por vírgulas, no formato aceito pelo mpv, por
/// exemplo `cookies-from-browser=firefox` ou
/// `js-runtimes=quickjs:/caminho/qjs,extractor-args=youtube:player_client=web`.
/// Vírgulas dentro de valores podem ser escapadas com `\,`.
///
/// O valor no `config.json` usa o formato `chave=valor,chave=valor` (como o
/// `--ytdl-raw-options` do mpv). Para chamadas diretas ao `yt-dlp`, cada par
/// vira `--chave=valor`.
pub fn ytdlp_argumentos_extras() -> Vec<String> {
    ytdlp_raw_options()
        .map(|valor| converter_argumentos_ytdlp(&valor))
        .unwrap_or_default()
}

fn converter_argumentos_ytdlp(valor: &str) -> Vec<String> {
    dividir_opcoes(valor)
        .into_iter()
        .map(|parte| parte.trim().replace("\\,", ","))
        .filter(|parte| !parte.is_empty())
        .map(|parte| format!("--{parte}"))
        .collect()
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
    if let Ok(valor) = std::env::var("RUSTTUBE_YTDLP_RAW_OPTIONS") {
        let valor = valor.trim();
        if !valor.is_empty() {
            return match validar_ytdlp_raw_options(valor) {
                Ok(_) => "configuradas via ambiente (modo avançado; valor oculto)".to_string(),
                Err(e) => format!("inválidas no ambiente ({e})"),
            };
        }
    }

    let valor = fs::read_to_string(caminho_configuracao())
        .ok()
        .and_then(|texto| serde_json::from_str::<Value>(&texto).ok())
        .and_then(|configuracao| {
            configuracao
                .get("ytdlp_raw_options")?
                .as_str()
                .map(str::to_string)
        });

    match valor {
        None => "não configuradas".to_string(),
        Some(v) if v.trim().is_empty() => "não configuradas".to_string(),
        Some(v) => match validar_ytdlp_raw_options(v.trim()) {
            Ok(_) => "configuradas (modo avançado; valor oculto)".to_string(),
            Err(e) => format!("inválidas ({e})"),
        },
    }
}

fn validar_ytdlp_raw_options(valor: &str) -> Result<String, String> {
    if valor.chars().any(char::is_control) {
        return Err("não pode conter caracteres de controle ou quebra de linha".to_string());
    }
    if valor.len() > 500 {
        return Err("valor muito longo".to_string());
    }

    for parte in dividir_opcoes(valor) {
        let parte = parte.trim();
        if parte.is_empty() {
            return Err("contém opção vazia (vírgulas extras)".to_string());
        }
        if parte.starts_with('-') {
            return Err(format!("opção inválida `{parte}`: não use `--`"));
        }

        let chave = parte
            .split_once('=')
            .map(|(chave, _)| chave)
            .unwrap_or(parte)
            .trim();
        if chave.is_empty()
            || !chave
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(format!("chave de opção inválida: `{chave}`"));
        }
    }

    Ok(valor.to_string())
}

/// Divide opções por vírgulas não escapadas (`\,`).
fn dividir_opcoes(valor: &str) -> Vec<&str> {
    let mut partes = Vec::new();
    let mut inicio = 0;
    let mut escapado = false;

    for (indice, caractere) in valor.char_indices() {
        if escapado {
            escapado = false;
            continue;
        }
        match caractere {
            '\\' => escapado = true,
            ',' => {
                partes.push(&valor[inicio..indice]);
                inicio = indice + 1;
            }
            _ => {}
        }
    }
    partes.push(&valor[inicio..]);
    partes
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

    #[test]
    fn aceita_opcoes_do_ytdlp() {
        assert!(validar_ytdlp_raw_options("cookies-from-browser=firefox").is_ok());
        assert!(validar_ytdlp_raw_options(
            "js-runtimes=quickjs:/usr/bin/qjs,extractor-args=youtube:player_client=web"
        )
        .is_ok());
        assert!(
            validar_ytdlp_raw_options("extractor-args=youtube:key=valor\\,com-virgula").is_ok()
        );
    }

    #[test]
    fn converte_opcoes_do_ytdlp_em_argumentos() {
        assert_eq!(
            converter_argumentos_ytdlp(
                "cookies-from-browser=firefox,js-runtimes=quickjs:/usr/bin/qjs"
            ),
            vec![
                "--cookies-from-browser=firefox".to_string(),
                "--js-runtimes=quickjs:/usr/bin/qjs".to_string()
            ]
        );
        assert_eq!(
            converter_argumentos_ytdlp("extractor-args=youtube:key=valor\\,com-virgula"),
            vec!["--extractor-args=youtube:key=valor,com-virgula".to_string()]
        );
    }

    #[test]
    fn rejeita_opcoes_do_ytdlp_invalidas() {
        assert!(validar_ytdlp_raw_options("cookies-from-browser=firefox\n").is_err());
        assert!(validar_ytdlp_raw_options("--cookies=arquivo").is_err());
        assert!(validar_ytdlp_raw_options("a=1,").is_err());
        assert!(validar_ytdlp_raw_options("chave com espaço=1").is_err());
        assert!(validar_ytdlp_raw_options("=valor").is_err());
        assert!(validar_ytdlp_raw_options("opcao=ok\u{0000}").is_err());
        let longo = format!("cookies={}", "a".repeat(600));
        assert!(validar_ytdlp_raw_options(&longo).is_err());
    }
}

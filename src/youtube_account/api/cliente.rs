// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::comando;
use crate::youtube_account::auth::armazenamento_tokens::Sessao;
use crate::youtube_account::erro::ErroConta;

const BASE_API: &str = "https://www.googleapis.com/youtube/v3";
static CONTADOR_TMP: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy)]
pub enum Metodo {
    Get,
    Post,
    Delete,
}

impl Metodo {
    fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Debug)]
pub struct RespostaApi {
    pub status: u16,
    pub corpo: String,
}

/// Executa chamada autenticada à YouTube Data API v3.
pub fn chamar(
    sessao: &Sessao,
    metodo: Metodo,
    recurso: &str,
    parametros: &[(&str, &str)],
    corpo_json: Option<&Value>,
) -> Result<Value, ErroConta> {
    let url = montar_url(recurso, parametros);
    let resposta = enviar(sessao, metodo, &url, corpo_json)?;
    interpretar_resposta(resposta)
}

fn montar_url(recurso: &str, parametros: &[(&str, &str)]) -> String {
    if parametros.is_empty() {
        return format!("{BASE_API}/{recurso}");
    }
    let query = parametros
        .iter()
        .map(|(k, v)| format!("{}={}", codificar(k), codificar(v)))
        .collect::<Vec<_>>()
        .join("&");
    format!("{BASE_API}/{recurso}?{query}")
}

fn enviar(
    sessao: &Sessao,
    metodo: Metodo,
    url: &str,
    corpo_json: Option<&Value>,
) -> Result<RespostaApi, ErroConta> {
    let dir = std::env::temp_dir().join("rusttube-oauth");
    fs::create_dir_all(&dir).map_err(|e| ErroConta::Ambiente {
        descricao: "criar diretório temporário da API".to_string(),
        fonte: e,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }

    let n = CONTADOR_TMP.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let caminho_body_out = dir.join(format!("resp-{pid}-{n}.json"));
    let caminho_body_in = dir.join(format!("req-{pid}-{n}.json"));

    let mut config = String::new();
    config.push_str("silent\nshow-error\n");
    config.push_str(&format!("request = \"{}\"\n", metodo.as_str()));
    config.push_str(&format!("url = \"{}\"\n", escapar_curl_config(url)));
    config.push_str(&format!(
        "header = \"Authorization: Bearer {}\"\n",
        escapar_curl_config(&sessao.access_token)
    ));
    config.push_str("header = \"Accept: application/json\"\n");

    if let Some(body) = corpo_json {
        let texto = body.to_string();
        escrever_0600(&caminho_body_in, &texto)?;
        config.push_str("header = \"Content-Type: application/json\"\n");
        config.push_str(&format!(
            "data-binary = \"@{}\"\n",
            escapar_curl_config(&caminho_body_in.to_string_lossy())
        ));
    }

    config.push_str(&format!(
        "output = \"{}\"\n",
        escapar_curl_config(&caminho_body_out.to_string_lossy())
    ));
    config.push_str("write-out = \"%{http_code}\"\n");

    let args = ["--config", "-"];
    let resultado = comando::capturar_com_entrada("curl", &args, &config);

    // Limpa body de request (pode conter dados). Body de resposta não tem segredo.
    let _ = fs::remove_file(&caminho_body_in);

    let status_texto =
        resultado.map_err(|e| ErroConta::Rede(format!("falha ao chamar API: {e}")))?;
    let status: u16 = status_texto.trim().parse().unwrap_or(0);
    let corpo = fs::read_to_string(&caminho_body_out).unwrap_or_default();
    let _ = fs::remove_file(&caminho_body_out);

    Ok(RespostaApi { status, corpo })
}

fn interpretar_resposta(resp: RespostaApi) -> Result<Value, ErroConta> {
    let valor: Value = serde_json::from_str(&resp.corpo).unwrap_or(Value::Null);
    if (200..300).contains(&resp.status) {
        if valor.is_null() && !resp.corpo.trim().is_empty() {
            return Err(ErroConta::RespostaInvalida {
                contexto: "API do YouTube".to_string(),
                motivo: "JSON inválido".to_string(),
            });
        }
        return Ok(valor);
    }

    let (motivo, mensagem) = extrair_erro_api(&valor);
    if resp.status == 401 {
        return Err(ErroConta::SessaoExpirada);
    }
    Err(ErroConta::Api {
        codigo: resp.status,
        motivo,
        mensagem,
    })
}

fn extrair_erro_api(valor: &Value) -> (String, String) {
    let erro = &valor["error"];
    let mensagem = erro
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("erro desconhecido")
        .to_string();
    let motivo = erro
        .get("errors")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(|e| e.get("reason"))
        .and_then(Value::as_str)
        .or_else(|| erro.get("status").and_then(Value::as_str))
        .unwrap_or("erro")
        .to_string();
    (motivo, mensagem)
}

fn escrever_0600(caminho: &Path, conteudo: &str) -> Result<(), ErroConta> {
    fs::write(caminho, conteudo).map_err(|e| ErroConta::Ambiente {
        descricao: format!("gravar {}", caminho.display()),
        fonte: e,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(caminho, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn escapar_curl_config(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\n', '\r'], "")
}

fn codificar(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => {
                out.push('%');
                out.push(hex((b >> 4) & 0x0f));
                out.push(hex(b & 0x0f));
            }
        }
    }
    out
}

fn hex(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        _ => (b'A' + (n - 10)) as char,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn monta_url_com_query() {
        let url = montar_url("channels", &[("part", "snippet"), ("mine", "true")]);
        assert_eq!(
            url,
            "https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true"
        );
    }

    #[test]
    fn extrai_erro_api() {
        let v =
            json!({"error":{"code":403,"message":"quota","errors":[{"reason":"quotaExceeded"}]}});
        let (motivo, msg) = extrair_erro_api(&v);
        assert_eq!(motivo, "quotaExceeded");
        assert_eq!(msg, "quota");
    }

    #[test]
    fn interpreta_401_como_sessao_expirada() {
        let r = RespostaApi {
            status: 401,
            corpo: "{}".to_string(),
        };
        let e = interpretar_resposta(r).unwrap_err();
        assert!(matches!(e, ErroConta::SessaoExpirada));
    }
}

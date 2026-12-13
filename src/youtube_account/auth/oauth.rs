// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use serde_json::Value;

use crate::comando;
use crate::youtube_account::auth::pkce::{self, Pkce};
use crate::youtube_account::erro::ErroConta;

const ENDPOINT_AUTH: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const ENDPOINT_TOKEN: &str = "https://oauth2.googleapis.com/token";
const TIMEOUT_LOGIN: Duration = Duration::from_secs(300);

/// Configuração OAuth do aplicativo desktop (sem segredo embutido).
#[derive(Debug, Clone)]
pub struct ConfigOAuth {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub escopos: Vec<String>,
}

impl ConfigOAuth {
    /// Carrega configuração de variáveis de ambiente.
    ///
    /// - `RUSTTUBE_GOOGLE_CLIENT_ID` (obrigatória)
    /// - `RUSTTUBE_GOOGLE_CLIENT_SECRET` (opcional; cliente desktop é público)
    pub fn carregar(escopos: Vec<String>) -> Result<Self, ErroConta> {
        let client_id = std::env::var("RUSTTUBE_GOOGLE_CLIENT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .ok_or_else(|| {
                ErroConta::ConfiguracaoOAuth(
                    "defina RUSTTUBE_GOOGLE_CLIENT_ID (cliente OAuth Desktop no Google Cloud)"
                        .to_string(),
                )
            })?;
        let client_secret = std::env::var("RUSTTUBE_GOOGLE_CLIENT_SECRET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        if escopos.is_empty() {
            return Err(ErroConta::ConfiguracaoOAuth(
                "nenhum escopo OAuth informado".to_string(),
            ));
        }
        Ok(Self {
            client_id,
            client_secret,
            escopos,
        })
    }
}

/// Tokens retornados pelo endpoint OAuth (dados sensíveis — não logar).
#[derive(Debug, Clone)]
pub struct TokensOAuth {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expira_em_segundos: Option<u64>,
    pub escopos: Vec<String>,
    pub tipo_token: String,
}

/// Resultado de uma autorização concluída (antes de persistir).
#[derive(Debug, Clone)]
pub struct AutorizacaoConcluida {
    pub tokens: TokensOAuth,
}

/// Inicia login OAuth no navegador e aguarda callback local.
///
/// Não persiste tokens (fase 3). Retorna tokens para o chamador decidir.
pub fn entrar(config: &ConfigOAuth) -> Result<AutorizacaoConcluida, ErroConta> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| ErroConta::Ambiente {
        descricao: "abrir listener local para callback OAuth".to_string(),
        fonte: e,
    })?;
    let porta = listener
        .local_addr()
        .map_err(|e| ErroConta::Ambiente {
            descricao: "obter porta do callback OAuth".to_string(),
            fonte: e,
        })?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{porta}");
    let pkce = pkce::gerar()?;
    let state = pkce::gerar_state()?;
    let url = montar_url_autorizacao(config, &redirect_uri, &state, &pkce);

    abrir_navegador(&url)?;

    let codigo = aguardar_callback(listener, &state)?;
    let tokens = trocar_codigo_por_tokens(config, &codigo, &redirect_uri, &pkce)?;
    Ok(AutorizacaoConcluida { tokens })
}

fn montar_url_autorizacao(
    config: &ConfigOAuth,
    redirect_uri: &str,
    state: &str,
    pkce: &Pkce,
) -> String {
    let escopo = config.escopos.join(" ");
    let params = [
        ("client_id", config.client_id.as_str()),
        ("redirect_uri", redirect_uri),
        ("response_type", "code"),
        ("scope", escopo.as_str()),
        ("state", state),
        ("code_challenge", pkce.desafio.as_str()),
        ("code_challenge_method", pkce.metodo),
        ("access_type", "offline"),
        ("prompt", "consent"),
    ];
    format!("{ENDPOINT_AUTH}?{}", codificar_form(&params))
}

fn abrir_navegador(url: &str) -> Result<(), ErroConta> {
    let status = std::process::Command::new("xdg-open")
        .arg(url)
        .status()
        .or_else(|_| {
            std::process::Command::new("gio")
                .args(["open", url])
                .status()
        })
        .map_err(|fonte| ErroConta::NavegadorNaoAberto { fonte })?;
    if status.success() {
        Ok(())
    } else {
        Err(ErroConta::NavegadorNaoAberto {
            fonte: std::io::Error::other(format!("comando de abertura retornou {status}")),
        })
    }
}

fn aguardar_callback(listener: TcpListener, state_esperado: &str) -> Result<String, ErroConta> {
    listener
        .set_nonblocking(true)
        .map_err(|e| ErroConta::Ambiente {
            descricao: "configurar callback OAuth".to_string(),
            fonte: e,
        })?;

    let prazo = std::time::Instant::now() + TIMEOUT_LOGIN;
    loop {
        if std::time::Instant::now() > prazo {
            return Err(ErroConta::LoginExpirado);
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let caminho = extrair_caminho(&req);
                let resultado = tratar_callback(&caminho, state_esperado);
                let (status, corpo) = match &resultado {
                    Ok(_) => (
                        "200 OK",
                        "<html><body><h3>Login concluido</h3><p>Voce pode voltar ao RustTube.</p></body></html>",
                    ),
                    Err(_) => (
                        "400 Bad Request",
                        "<html><body><h3>Falha no login</h3><p>Volte ao RustTube para ver o erro.</p></body></html>",
                    ),
                };
                let _ = responder_http(&mut stream, status, corpo);
                return resultado;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                return Err(ErroConta::Ambiente {
                    descricao: "aguardar callback OAuth".to_string(),
                    fonte: e,
                })
            }
        }
    }
}

fn responder_http(
    stream: &mut std::net::TcpStream,
    status: &str,
    corpo: &str,
) -> std::io::Result<()> {
    let resposta = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}",
        corpo.len()
    );
    stream.write_all(resposta.as_bytes())?;
    stream.flush()
}

fn extrair_caminho(req: &str) -> String {
    let linha = req.lines().next().unwrap_or("");
    linha.split_whitespace().nth(1).unwrap_or("/").to_string()
}

fn tratar_callback(caminho: &str, state_esperado: &str) -> Result<String, ErroConta> {
    let consulta = caminho.split_once('?').map(|(_, q)| q).unwrap_or("");
    let params = parse_query(consulta);

    if let Some(erro) = params.get("error") {
        let descricao = params
            .get("error_description")
            .cloned()
            .unwrap_or_else(|| erro.clone());
        if erro == "access_denied" {
            return Err(ErroConta::LoginCancelado);
        }
        return Err(ErroConta::CallbackInvalido(descricao));
    }

    let state = params
        .get("state")
        .ok_or_else(|| ErroConta::CallbackInvalido("state ausente".to_string()))?;
    if state != state_esperado {
        return Err(ErroConta::CallbackInvalido("state inválido".to_string()));
    }

    let codigo = params
        .get("code")
        .filter(|c| !c.is_empty())
        .ok_or_else(|| ErroConta::CallbackInvalido("código de autorização ausente".to_string()))?;
    Ok(codigo.clone())
}

fn parse_query(consulta: &str) -> std::collections::HashMap<String, String> {
    let mut mapa = std::collections::HashMap::new();
    for par in consulta.split('&') {
        if par.is_empty() {
            continue;
        }
        let (k, v) = par.split_once('=').unwrap_or((par, ""));
        mapa.insert(decodificar_url(k), decodificar_url(v));
    }
    mapa
}

fn trocar_codigo_por_tokens(
    config: &ConfigOAuth,
    codigo: &str,
    redirect_uri: &str,
    pkce: &Pkce,
) -> Result<TokensOAuth, ErroConta> {
    let mut params: Vec<(&str, &str)> = vec![
        ("client_id", config.client_id.as_str()),
        ("code", codigo),
        ("code_verifier", pkce.verificador.as_str()),
        ("grant_type", "authorization_code"),
        ("redirect_uri", redirect_uri),
    ];
    let segredo;
    if let Some(s) = config.client_secret.as_deref() {
        segredo = s.to_string();
        params.push(("client_secret", segredo.as_str()));
    }

    let corpo = codificar_form(&params);
    let saida = comando::capturar_com_entrada(
        "curl",
        &[
            "-sS",
            "--max-time",
            "30",
            "-H",
            "Content-Type: application/x-www-form-urlencoded",
            "--data-binary",
            "@-",
            ENDPOINT_TOKEN,
        ],
        &corpo,
    )
    .map_err(|e| ErroConta::Rede(format!("falha ao trocar código por token: {e}")))?;

    interpretar_resposta_token(&saida)
}

/// Interpreta resposta JSON do endpoint de token.
pub fn interpretar_resposta_token(saida: &str) -> Result<TokensOAuth, ErroConta> {
    let valor: Value = serde_json::from_str(saida).map_err(|e| ErroConta::RespostaInvalida {
        contexto: "token OAuth".to_string(),
        motivo: e.to_string(),
    })?;

    if let Some(erro) = valor.get("error").and_then(Value::as_str) {
        let descricao = valor
            .get("error_description")
            .and_then(Value::as_str)
            .unwrap_or(erro);
        if erro == "invalid_grant" {
            return Err(ErroConta::SessaoExpirada);
        }
        return Err(ErroConta::CallbackInvalido(descricao.to_string()));
    }

    let access_token = valor
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ErroConta::RespostaInvalida {
            contexto: "token OAuth".to_string(),
            motivo: "access_token ausente".to_string(),
        })?
        .to_string();

    let refresh_token = valor
        .get("refresh_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let expira_em_segundos = valor.get("expires_in").and_then(Value::as_u64);
    let tipo_token = valor
        .get("token_type")
        .and_then(Value::as_str)
        .unwrap_or("Bearer")
        .to_string();
    let escopos = valor
        .get("scope")
        .and_then(Value::as_str)
        .unwrap_or("")
        .split_whitespace()
        .map(str::to_string)
        .collect();

    Ok(TokensOAuth {
        access_token,
        refresh_token,
        expira_em_segundos,
        escopos,
        tipo_token,
    })
}

/// Renova o access token usando refresh token.
pub fn renovar_access_token(
    config: &ConfigOAuth,
    refresh_token: &str,
) -> Result<TokensOAuth, ErroConta> {
    let mut params: Vec<(&str, &str)> = vec![
        ("client_id", config.client_id.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ];
    let segredo;
    if let Some(s) = config.client_secret.as_deref() {
        segredo = s.to_string();
        params.push(("client_secret", segredo.as_str()));
    }
    let corpo = codificar_form(&params);
    let saida = comando::capturar_com_entrada(
        "curl",
        &[
            "-sS",
            "--max-time",
            "30",
            "-H",
            "Content-Type: application/x-www-form-urlencoded",
            "--data-binary",
            "@-",
            ENDPOINT_TOKEN,
        ],
        &corpo,
    )
    .map_err(|e| ErroConta::Rede(format!("falha ao renovar token: {e}")))?;
    interpretar_resposta_token(&saida)
}

fn codificar_form(params: &[(&str, &str)]) -> String {
    params
        .iter()
        .map(|(k, v)| format!("{}={}", codificar_url(k), codificar_url(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn codificar_url(s: &str) -> String {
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

fn decodificar_url(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                if let (Some(a), Some(b)) = (de_hex(bytes[i + 1]), de_hex(bytes[i + 2])) {
                    out.push((a << 4) | b);
                    i += 3;
                    continue;
                }
                out.push(bytes[i]);
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        _ => (b'A' + (n - 10)) as char,
    }
}

fn de_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn parse_query_decodifica() {
        let m = parse_query("code=abc%2F123&state=x+y&empty=");
        assert_eq!(m.get("code").map(String::as_str), Some("abc/123"));
        assert_eq!(m.get("state").map(String::as_str), Some("x y"));
        assert_eq!(m.get("empty").map(String::as_str), Some(""));
    }

    #[test]
    fn callback_rejeita_state_invalido() {
        let err = tratar_callback("/?code=ok&state=errado", "certo").unwrap_err();
        assert!(matches!(err, ErroConta::CallbackInvalido(_)));
    }

    #[test]
    fn callback_aceita_codigo_valido() {
        let codigo = tratar_callback("/?code=abc&state=ok", "ok").unwrap();
        assert_eq!(codigo, "abc");
    }

    #[test]
    fn callback_detecta_access_denied() {
        let err = tratar_callback("/?error=access_denied&state=ok", "ok").unwrap_err();
        assert!(matches!(err, ErroConta::LoginCancelado));
    }

    #[test]
    fn interpreta_token_sucesso() {
        let json = r#"{"access_token":"at","refresh_token":"rt","expires_in":3600,"scope":"a b","token_type":"Bearer"}"#;
        let t = interpretar_resposta_token(json).expect("token");
        assert_eq!(t.access_token, "at");
        assert_eq!(t.refresh_token.as_deref(), Some("rt"));
        assert_eq!(t.expira_em_segundos, Some(3600));
        assert_eq!(t.escopos, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn interpreta_invalid_grant() {
        let json = r#"{"error":"invalid_grant","error_description":"Bad Request"}"#;
        let err = interpretar_resposta_token(json).unwrap_err();
        assert!(matches!(err, ErroConta::SessaoExpirada));
    }

    #[test]
    fn monta_url_sem_vazar_nada_no_codigo() {
        let cfg = ConfigOAuth {
            client_id: "id123.apps.googleusercontent.com".to_string(),
            client_secret: None,
            escopos: vec!["https://www.googleapis.com/auth/youtube.readonly".to_string()],
        };
        let pkce = Pkce {
            verificador: "ver".to_string(),
            desafio: "des".to_string(),
            metodo: "S256",
        };
        let url = montar_url_autorizacao(&cfg, "http://127.0.0.1:1234", "st", &pkce);
        assert!(url.starts_with(ENDPOINT_AUTH));
        assert!(url.contains("client_id=id123.apps.googleusercontent.com"));
        assert!(url.contains("code_challenge=des"));
        assert!(url.contains("state=st"));
        assert!(url.contains("access_type=offline"));
    }
}

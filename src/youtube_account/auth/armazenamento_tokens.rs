// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::youtube_account::auth::oauth::TokensOAuth;
use crate::youtube_account::erro::ErroConta;

const SERVICO_KEYRING: &str = "rusttube-youtube";
const USUARIO_KEYRING: &str = "conta-padrao";

/// Sessão persistida (sem expor segredos em Display/Debug acidental de logs).
#[derive(Clone)]
pub struct Sessao {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expira_em_unix: Option<u64>,
    pub escopos: Vec<String>,
    pub tipo_token: String,
}

impl std::fmt::Debug for Sessao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sessao")
            .field("tem_access_token", &!self.access_token.is_empty())
            .field("tem_refresh_token", &self.refresh_token.is_some())
            .field("expira_em_unix", &self.expira_em_unix)
            .field("escopos", &self.escopos)
            .field("tipo_token", &self.tipo_token)
            .finish()
    }
}

impl Sessao {
    /// Constrói sessão a partir dos tokens OAuth recebidos.
    pub fn de_tokens(tokens: TokensOAuth) -> Self {
        let expira_em_unix = tokens
            .expira_em_segundos
            .and_then(|s| agora_unix().checked_add(s));
        Self {
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            expira_em_unix,
            escopos: tokens.escopos,
            tipo_token: tokens.tipo_token,
        }
    }

    /// Indica se o access token está expirado (com margem de 60s).
    pub fn expirada(&self) -> bool {
        match self.expira_em_unix {
            Some(exp) => agora_unix().saturating_add(60) >= exp,
            None => false,
        }
    }

    /// Atualiza access token/expiração após refresh (preserva refresh token se não vier novo).
    pub fn atualizar_com_refresh(&mut self, tokens: TokensOAuth) {
        self.access_token = tokens.access_token;
        if tokens.refresh_token.is_some() {
            self.refresh_token = tokens.refresh_token;
        }
        if let Some(s) = tokens.expira_em_segundos {
            self.expira_em_unix = agora_unix().checked_add(s);
        }
        if !tokens.escopos.is_empty() {
            self.escopos = tokens.escopos;
        }
        if !tokens.tipo_token.is_empty() {
            self.tipo_token = tokens.tipo_token;
        }
    }
}

pub fn salvar(sessao: &Sessao) -> Result<(), ErroConta> {
    let entrada = entrada_keyring()?;
    let payload = serializar(sessao);
    entrada.set_password(&payload).map_err(|e| {
        ErroConta::ArmazenamentoIndisponivel(format!("não foi possível salvar no keyring: {e}"))
    })
}

pub fn carregar() -> Result<Option<Sessao>, ErroConta> {
    let entrada = entrada_keyring()?;
    match entrada.get_password() {
        Ok(payload) => Ok(Some(deserializar(&payload)?)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(ErroConta::ArmazenamentoIndisponivel(format!(
            "não foi possível ler o keyring: {e}"
        ))),
    }
}

pub fn remover() -> Result<(), ErroConta> {
    let entrada = entrada_keyring()?;
    match entrada.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(ErroConta::ArmazenamentoIndisponivel(format!(
            "não foi possível remover do keyring: {e}"
        ))),
    }
}

fn entrada_keyring() -> Result<keyring::Entry, ErroConta> {
    keyring::Entry::new(SERVICO_KEYRING, USUARIO_KEYRING)
        .map_err(|e| ErroConta::ArmazenamentoIndisponivel(format!("keyring indisponível: {e}")))
}

fn serializar(sessao: &Sessao) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert("access_token".to_string(), json!(sessao.access_token));
    if let Some(rt) = &sessao.refresh_token {
        obj.insert("refresh_token".to_string(), json!(rt));
    }
    if let Some(exp) = sessao.expira_em_unix {
        obj.insert("expira_em_unix".to_string(), json!(exp));
    }
    obj.insert("escopos".to_string(), json!(sessao.escopos));
    obj.insert("tipo_token".to_string(), json!(sessao.tipo_token));
    Value::Object(obj).to_string()
}

fn deserializar(payload: &str) -> Result<Sessao, ErroConta> {
    let v: Value = serde_json::from_str(payload).map_err(|e| ErroConta::RespostaInvalida {
        contexto: "sessão do keyring".to_string(),
        motivo: e.to_string(),
    })?;
    let access_token = v
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ErroConta::RespostaInvalida {
            contexto: "sessão do keyring".to_string(),
            motivo: "access_token ausente".to_string(),
        })?
        .to_string();
    Ok(Sessao {
        access_token,
        refresh_token: v
            .get("refresh_token")
            .and_then(Value::as_str)
            .map(str::to_string),
        expira_em_unix: v.get("expira_em_unix").and_then(Value::as_u64),
        escopos: v
            .get("escopos")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        tipo_token: v
            .get("token_type")
            .or_else(|| v.get("tipo_token"))
            .and_then(Value::as_str)
            .unwrap_or("Bearer")
            .to_string(),
    })
}

fn agora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn serializa_e_deserializa_sessao() {
        let sessao = Sessao {
            access_token: "at".to_string(),
            refresh_token: Some("rt".to_string()),
            expira_em_unix: Some(123),
            escopos: vec!["a".to_string()],
            tipo_token: "Bearer".to_string(),
        };
        let s = serializar(&sessao);
        let d = deserializar(&s).expect("deserializa");
        assert_eq!(d.access_token, "at");
        assert_eq!(d.refresh_token.as_deref(), Some("rt"));
        assert_eq!(d.expira_em_unix, Some(123));
        assert_eq!(d.escopos, vec!["a".to_string()]);
    }

    #[test]
    fn sessao_expirada_por_tempo() {
        let sessao = Sessao {
            access_token: "at".to_string(),
            refresh_token: None,
            expira_em_unix: Some(1),
            escopos: vec![],
            tipo_token: "Bearer".to_string(),
        };
        assert!(sessao.expirada());
    }
}

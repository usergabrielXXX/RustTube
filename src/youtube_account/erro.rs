// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fmt;
use std::io;

/// Erros do módulo de conta do YouTube.
///
/// Nenhuma variante deve carregar tokens, códigos OAuth ou cabeçalhos de
/// autorização.
#[derive(Debug)]
pub enum ErroConta {
    /// A funcionalidade ainda não foi implementada nesta fase.
    NaoImplementado(&'static str),
    /// A operação exige login, mas não há sessão autenticada.
    NaoAutenticado,
    /// O usuário cancelou o fluxo de login.
    LoginCancelado,
    /// Falha ao abrir o navegador padrão do sistema.
    NavegadorNaoAberto { fonte: io::Error },
    /// Configuração OAuth ausente ou inválida.
    ConfiguracaoOAuth(String),
    /// Callback OAuth inválido (state ausente/incorreto, erro do provedor etc.).
    CallbackInvalido(String),
    /// O fluxo de login expirou antes de concluir.
    LoginExpirado,
    /// O keyring/armazenamento seguro não está disponível.
    ArmazenamentoIndisponivel(String),
    /// Falha ao ler/gravar dados locais do módulo.
    Ambiente { descricao: String, fonte: io::Error },
    /// A resposta da API/local foi inesperada.
    RespostaInvalida { contexto: String, motivo: String },
    /// A API do YouTube recusou a requisição.
    Api {
        codigo: u16,
        motivo: String,
        mensagem: String,
    },
    /// A sessão expirou ou o refresh token não é mais válido.
    SessaoExpirada,
    /// Erro de rede/transporte ao chamar serviço externo.
    Rede(String),
}

impl fmt::Display for ErroConta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NaoImplementado(recurso) => {
                write!(f, "funcionalidade de conta ainda não implementada: {recurso}")
            }
            Self::NaoAutenticado => write!(f, "nenhuma conta do YouTube conectada"),
            Self::LoginCancelado => write!(f, "login cancelado pelo usuário"),
            Self::NavegadorNaoAberto { fonte } => {
                write!(f, "não foi possível abrir o navegador para login: {fonte}")
            }
            Self::ConfiguracaoOAuth(motivo) => {
                write!(f, "configuração OAuth inválida: {motivo}")
            }
            Self::CallbackInvalido(motivo) => {
                write!(f, "retorno do login inválido: {motivo}")
            }
            Self::LoginExpirado => write!(f, "o tempo para concluir o login expirou"),
            Self::ArmazenamentoIndisponivel(motivo) => write!(
                f,
                "armazenamento seguro indisponível (os tokens não serão salvos em texto puro): {motivo}"
            ),
            Self::Ambiente { descricao, fonte } => {
                write!(f, "falha ao preparar {descricao}: {fonte}")
            }
            Self::RespostaInvalida { contexto, motivo } => {
                write!(f, "resposta inesperada em {contexto}: {motivo}")
            }
            Self::Api {
                codigo,
                motivo,
                mensagem,
            } => write!(
                f,
                "a API do YouTube recusou a requisição (HTTP {codigo}, {motivo}): {mensagem}"
            ),
            Self::SessaoExpirada => write!(
                f,
                "a sessão do YouTube expirou; conecte a conta novamente"
            ),
            Self::Rede(motivo) => write!(f, "falha de rede na conta do YouTube: {motivo}"),
        }
    }
}

impl std::error::Error for ErroConta {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NavegadorNaoAberto { fonte } => Some(fonte),
            Self::Ambiente { fonte, .. } => Some(fonte),
            _ => None,
        }
    }
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fmt;
use std::io;

/// Erros do aplicativo, com mensagens em português.
#[derive(Debug)]
pub enum Erro {
    ComandoDesconhecido(String),
    ProgramaNaoEncontrado {
        programa: String,
        fonte: io::Error,
    },
    FalhaAoExecutar {
        programa: String,
        fonte: io::Error,
    },
    ComandoFalhou {
        programa: String,
        codigo: Option<i32>,
        saida_erro: String,
    },
    ArgumentoAusente(String),
    ArgumentoInvalido(String),
    RespostaInvalida {
        programa: String,
        motivo: String,
    },
    Ambiente {
        descricao: String,
        fonte: io::Error,
    },
    PlayerIndisponivel {
        motivo: String,
    },
    ComandoRejeitado {
        comando: String,
        motivo: String,
    },
    ChaveApiAusente,
    ApiYouTube {
        codigo: u16,
        motivo: String,
        mensagem: String,
    },
}

impl Erro {
    /// Indica se a falha foi causada por cota da API esgotada.
    pub fn cota_excedida(&self) -> bool {
        matches!(
            self,
            Self::ApiYouTube { motivo, .. }
                if motivo == "quotaExceeded" || motivo == "dailyLimitExceeded"
        )
    }
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ComandoDesconhecido(comando) => {
                write!(f, "comando desconhecido: {comando} (use --ajuda)")
            }
            Self::ProgramaNaoEncontrado { programa, .. } => {
                write!(f, "programa não encontrado: {programa}")
            }
            Self::FalhaAoExecutar { programa, fonte } => {
                write!(f, "falha ao executar {programa}: {fonte}")
            }
            Self::ComandoFalhou {
                programa,
                codigo,
                saida_erro,
            } => {
                write!(f, "{programa} falhou")?;
                if let Some(codigo) = codigo {
                    write!(f, " (código {codigo})")?;
                }
                if !saida_erro.is_empty() {
                    write!(f, ": {saida_erro}")?;
                }
                Ok(())
            }
            Self::ArgumentoAusente(argumento) => {
                write!(f, "falta o argumento: {argumento}")
            }
            Self::ArgumentoInvalido(motivo) => {
                write!(f, "argumento inválido: {motivo}")
            }
            Self::RespostaInvalida { programa, motivo } => {
                write!(f, "{programa} devolveu uma resposta inesperada: {motivo}")
            }
            Self::Ambiente { descricao, fonte } => {
                write!(f, "falha ao preparar {descricao}: {fonte}")
            }
            Self::PlayerIndisponivel { motivo } => {
                write!(f, "mpv indisponível: {motivo}")
            }
            Self::ComandoRejeitado { comando, motivo } => {
                write!(f, "o mpv recusou o comando `{comando}`: {motivo}")
            }
            Self::ChaveApiAusente => write!(
                f,
                "chave da API do YouTube não configurada (use {} ou {})",
                crate::configuracao::VARIAVEL_CHAVE,
                crate::configuracao::caminho_configuracao().display()
            ),
            Self::ApiYouTube {
                codigo,
                motivo,
                mensagem,
            } => write!(
                f,
                "a API do YouTube recusou a requisição (HTTP {codigo}, {motivo}): {mensagem}"
            ),
        }
    }
}

impl std::error::Error for Erro {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ProgramaNaoEncontrado { fonte, .. } | Self::FalhaAoExecutar { fonte, .. } => {
                Some(fonte)
            }
            Self::Ambiente { fonte, .. } => Some(fonte),
            _ => None,
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn identifica_cota_excedida() {
        let cota = Erro::ApiYouTube {
            codigo: 403,
            motivo: "quotaExceeded".to_string(),
            mensagem: "Quota exceeded".to_string(),
        };
        let limite = Erro::ApiYouTube {
            codigo: 403,
            motivo: "dailyLimitExceeded".to_string(),
            mensagem: "Daily limit".to_string(),
        };
        let outro = Erro::ApiYouTube {
            codigo: 400,
            motivo: "badRequest".to_string(),
            mensagem: "Requisição inválida".to_string(),
        };

        assert!(cota.cota_excedida());
        assert!(limite.cota_excedida());
        assert!(!outro.cota_excedida());
        assert!(!Erro::ChaveApiAusente.cota_excedida());
    }
}

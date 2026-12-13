// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::io::Write;
use std::process::{Command, Stdio};

use crate::erro::Erro;

/// Executa um programa e devolve a saída padrão.
///
/// Programas ausentes viram `Erro::ProgramaNaoEncontrado`, para o diagnóstico
/// distinguir "não instalado" de "falhou".
pub fn capturar(programa: &str, argumentos: &[&str]) -> Result<String, Erro> {
    let saida = Command::new(programa)
        .args(argumentos)
        .output()
        .map_err(|fonte| erro_ao_iniciar(programa, fonte))?;

    if !saida.status.success() {
        return Err(Erro::ComandoFalhou {
            programa: programa.to_string(),
            codigo: saida.status.code(),
            saida_erro: String::from_utf8_lossy(&saida.stderr).trim().to_string(),
        });
    }

    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}

/// Executa um programa, envia texto pela entrada padrão e devolve a saída.
///
/// É usado para entregar a chave da API ao `curl` por cabeçalho, sem deixá-la
/// visível na lista de processos.
pub fn capturar_com_entrada(
    programa: &str,
    argumentos: &[&str],
    entrada: &str,
) -> Result<String, Erro> {
    let mut filho = Command::new(programa)
        .args(argumentos)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|fonte| erro_ao_iniciar(programa, fonte))?;

    if let Some(mut stdin) = filho.stdin.take() {
        stdin
            .write_all(entrada.as_bytes())
            .map_err(|fonte| Erro::FalhaAoExecutar {
                programa: programa.to_string(),
                fonte,
            })?;
    }

    let saida = filho
        .wait_with_output()
        .map_err(|fonte| Erro::FalhaAoExecutar {
            programa: programa.to_string(),
            fonte,
        })?;

    if !saida.status.success() {
        return Err(Erro::ComandoFalhou {
            programa: programa.to_string(),
            codigo: saida.status.code(),
            saida_erro: String::from_utf8_lossy(&saida.stderr).trim().to_string(),
        });
    }

    Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
}

fn erro_ao_iniciar(programa: &str, fonte: std::io::Error) -> Erro {
    if fonte.kind() == std::io::ErrorKind::NotFound {
        Erro::ProgramaNaoEncontrado {
            programa: programa.to_string(),
            fonte,
        }
    } else {
        Erro::FalhaAoExecutar {
            programa: programa.to_string(),
            fonte,
        }
    }
}

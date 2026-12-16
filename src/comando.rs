// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::io::{Read, Write};
use std::process::{Command, Stdio};

use crate::erro::Erro;

/// Limite padrão para saída capturada (8 MiB).
pub const LIMITE_SAIDA_PADRAO: usize = 8 * 1024 * 1024;
/// Limite para respostas de API/RSS (4 MiB).
pub const LIMITE_SAIDA_REDE: usize = 4 * 1024 * 1024;

fn ler_limitado(
    mut leitor: impl Read,
    limite: usize,
    programa: &str,
    fluxo: &str,
) -> Result<Vec<u8>, Erro> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let lidos = leitor
            .read(&mut chunk)
            .map_err(|fonte| Erro::FalhaAoExecutar {
                programa: programa.to_string(),
                fonte,
            })?;
        if lidos == 0 {
            break;
        }
        if buffer.len().saturating_add(lidos) > limite {
            return Err(Erro::FalhaAoExecutar {
                programa: programa.to_string(),
                fonte: std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("{fluxo} excedeu o limite de {limite} bytes"),
                ),
            });
        }
        buffer.extend_from_slice(&chunk[..lidos]);
    }
    Ok(buffer)
}

/// Executa um programa e devolve a saída padrão.
pub fn capturar(programa: &str, argumentos: &[&str]) -> Result<String, Erro> {
    capturar_limitado(programa, argumentos, LIMITE_SAIDA_PADRAO)
}

/// Executa um programa e devolve a saída padrão, com limite de bytes.
pub fn capturar_limitado(
    programa: &str,
    argumentos: &[&str],
    limite: usize,
) -> Result<String, Erro> {
    let mut filho = Command::new(programa)
        .args(argumentos)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|fonte| erro_ao_iniciar(programa, fonte))?;

    let stdout = filho.stdout.take().ok_or_else(|| Erro::FalhaAoExecutar {
        programa: programa.to_string(),
        fonte: std::io::Error::other("stdout indisponível"),
    })?;
    let stderr = filho.stderr.take().ok_or_else(|| Erro::FalhaAoExecutar {
        programa: programa.to_string(),
        fonte: std::io::Error::other("stderr indisponível"),
    })?;

    let saida_bytes = ler_limitado(stdout, limite, programa, "stdout")?;
    let erro_bytes = ler_limitado(stderr, limite.min(1024 * 1024), programa, "stderr")?;

    let status = filho.wait().map_err(|fonte| Erro::FalhaAoExecutar {
        programa: programa.to_string(),
        fonte,
    })?;

    if !status.success() {
        return Err(Erro::ComandoFalhou {
            programa: programa.to_string(),
            codigo: status.code(),
            saida_erro: String::from_utf8_lossy(&erro_bytes).trim().to_string(),
        });
    }

    Ok(String::from_utf8_lossy(&saida_bytes).into_owned())
}

/// Executa um programa, envia texto pela entrada padrão e devolve a saída,
/// com limite de bytes.
pub fn capturar_com_entrada_limitado(
    programa: &str,
    argumentos: &[&str],
    entrada: &str,
    limite: usize,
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

    let stdout = filho.stdout.take().ok_or_else(|| Erro::FalhaAoExecutar {
        programa: programa.to_string(),
        fonte: std::io::Error::other("stdout indisponível"),
    })?;
    let stderr = filho.stderr.take().ok_or_else(|| Erro::FalhaAoExecutar {
        programa: programa.to_string(),
        fonte: std::io::Error::other("stderr indisponível"),
    })?;

    let programa_err = programa.to_string();
    let leitor_erro =
        std::thread::spawn(move || ler_limitado(stderr, 1024 * 1024, &programa_err, "stderr"));

    let saida_bytes = ler_limitado(stdout, limite, programa, "stdout")?;
    let erro_bytes = leitor_erro.join().unwrap_or_else(|_| Ok(Vec::new()))?;

    let status = filho.wait().map_err(|fonte| Erro::FalhaAoExecutar {
        programa: programa.to_string(),
        fonte,
    })?;

    if !status.success() {
        return Err(Erro::ComandoFalhou {
            programa: programa.to_string(),
            codigo: status.code(),
            saida_erro: String::from_utf8_lossy(&erro_bytes).trim().to_string(),
        });
    }

    Ok(String::from_utf8_lossy(&saida_bytes).into_owned())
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

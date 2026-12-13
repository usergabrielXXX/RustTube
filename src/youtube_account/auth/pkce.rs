// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use sha2::{Digest, Sha256};

use crate::youtube_account::erro::ErroConta;

/// Par PKCE (verificador + desafio S256).
#[derive(Debug, Clone)]
pub struct Pkce {
    pub verificador: String,
    pub desafio: String,
    pub metodo: &'static str,
}

/// Gera um verificador PKCE e o desafio S256 correspondente.
pub fn gerar() -> Result<Pkce, ErroConta> {
    let verificador = gerar_verificador()?;
    let desafio = desafio_s256(&verificador);
    Ok(Pkce {
        verificador,
        desafio,
        metodo: "S256",
    })
}

fn gerar_verificador() -> Result<String, ErroConta> {
    // 64 bytes aleatórios => 86 chars em base64url (sem padding), dentro de 43..128.
    let mut bytes = [0u8; 64];
    getrandom::fill(&mut bytes).map_err(|e| ErroConta::Ambiente {
        descricao: "gerar aleatoriedade para PKCE".to_string(),
        fonte: std::io::Error::other(e.to_string()),
    })?;
    Ok(codificar_base64url(&bytes))
}

fn desafio_s256(verificador: &str) -> String {
    let hash = Sha256::digest(verificador.as_bytes());
    codificar_base64url(&hash)
}

/// Codifica bytes em base64url sem padding (RFC 7636 / RFC 4648).
pub fn codificar_base64url(bytes: &[u8]) -> String {
    const ALFABETO: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut saida = String::with_capacity((bytes.len() * 4).div_ceil(3));

    for bloco in bytes.chunks(3) {
        let b0 = bloco[0] as u32;
        let b1 = bloco.get(1).copied().unwrap_or(0) as u32;
        let b2 = bloco.get(2).copied().unwrap_or(0) as u32;
        let combinado = (b0 << 16) | (b1 << 8) | b2;

        saida.push(ALFABETO[((combinado >> 18) & 0x3f) as usize] as char);
        saida.push(ALFABETO[((combinado >> 12) & 0x3f) as usize] as char);
        if bloco.len() > 1 {
            saida.push(ALFABETO[((combinado >> 6) & 0x3f) as usize] as char);
        }
        if bloco.len() > 2 {
            saida.push(ALFABETO[(combinado & 0x3f) as usize] as char);
        }
    }

    saida
}

/// Gera um valor `state` criptograficamente aleatório.
pub fn gerar_state() -> Result<String, ErroConta> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| ErroConta::Ambiente {
        descricao: "gerar state OAuth".to_string(),
        fonte: std::io::Error::other(e.to_string()),
    })?;
    Ok(codificar_base64url(&bytes))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn base64url_sem_padding() {
        // RFC 7636 Appendix B: hash conhecido.
        assert_eq!(codificar_base64url(b""), "");
        assert_eq!(codificar_base64url(b"f"), "Zg");
        assert_eq!(codificar_base64url(b"fo"), "Zm8");
        assert_eq!(codificar_base64url(b"foo"), "Zm9v");
    }

    #[test]
    fn desafio_s256_do_rfc7636() {
        // RFC 7636 Appendix B example.
        let verificador = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            desafio_s256(verificador),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn gera_verificador_com_tamanho_valido() {
        let pkce = gerar().expect("pkce");
        assert!(pkce.verificador.len() >= 43 && pkce.verificador.len() <= 128);
        assert_eq!(pkce.metodo, "S256");
        assert!(!pkce.desafio.is_empty());
        assert_ne!(pkce.verificador, pkce.desafio);
    }

    #[test]
    fn state_tem_entropia_e_tamanho() {
        let a = gerar_state().expect("state a");
        let b = gerar_state().expect("state b");
        assert_ne!(a, b);
        assert!(a.len() >= 43);
    }
}

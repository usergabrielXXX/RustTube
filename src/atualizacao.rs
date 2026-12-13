// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use crate::{comando, erro::Erro};

const REPO: &str = "usergabrielXXX/RustTube";
const LATEST_URL: &str = "https://github.com/usergabrielXXX/RustTube/releases/latest";

#[derive(Debug, Clone)]
pub struct Atualizacao {
    pub versao_atual: String,
    pub versao_nova: String,
    pub url: String,
    pub asset_deb: Option<String>,
    pub asset_sha256: Option<String>,
    pub asset_asc: Option<String>,
}

pub fn verificar() -> Result<Option<Atualizacao>, Erro> {
    // Usa o redirecionamento da página de release (não depende da API e
    // evita limite de taxa do GitHub).
    let bruto = comando::capturar(
        "curl",
        &[
            "-sS",
            "-o",
            "/dev/null",
            "-I",
            "-w",
            "%{http_code}\n%{redirect_url}",
            LATEST_URL,
        ],
    )?;

    let mut linhas = bruto.lines();
    let codigo = linhas.next().unwrap_or_default().trim();
    let location = linhas.next().unwrap_or_default().trim();

    if codigo == "404" {
        return Ok(None);
    }
    if codigo != "200" && codigo != "301" && codigo != "302" {
        return Err(Erro::RespostaInvalida {
            programa: "GitHub".to_string(),
            motivo: format!("HTTP {codigo}"),
        });
    }

    // Sem release publicada o GitHub redireciona para /releases (sem tag).
    let tag = match location.rsplit("/tag/").nth(1) {
        Some(tag) if !tag.trim().is_empty() => tag.trim().trim_start_matches('v').to_string(),
        _ => return Ok(None),
    };

    let atual = env!("CARGO_PKG_VERSION").to_string();
    if !versao_mais_nova(&tag, &atual) {
        return Ok(None);
    }

    let url = format!("https://github.com/{REPO}/releases/tag/v{tag}");
    let nome_deb = format!("rusttube_{tag}_amd64.deb");
    let asset_deb = Some(format!(
        "https://github.com/{REPO}/releases/download/v{tag}/{nome_deb}"
    ));
    let asset_sha256 = Some(format!(
        "https://github.com/{REPO}/releases/download/v{tag}/{nome_deb}.sha256"
    ));
    let asset_asc = Some(format!(
        "https://github.com/{REPO}/releases/download/v{tag}/{nome_deb}.asc"
    ));

    Ok(Some(Atualizacao {
        versao_atual: atual,
        versao_nova: tag,
        url,
        asset_deb,
        asset_sha256,
        asset_asc,
    }))
}

const CHAVE_PUBLICA_GPG: &str = include_str!("../docs/rusttube-signing-public.asc");

pub fn instalar_deb_verificado_com_assinatura(
    url: &str,
    url_sha256: Option<&str>,
    url_asc: Option<&str>,
) -> Result<(), Erro> {
    let base = std::env::temp_dir().join(format!(
        "rusttube-update-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    ));
    let destino = base.with_extension("deb");
    let destino_sha = base.with_extension("deb.sha256");
    let destino_asc = base.with_extension("deb.asc");
    let destino_str = destino.to_string_lossy().to_string();
    let destino_sha_str = destino_sha.to_string_lossy().to_string();
    let destino_asc_str = destino_asc.to_string_lossy().to_string();

    let resultado = (|| {
        comando::capturar("curl", &["-fL", "-o", &destino_str, url])?;

        let url_sha256 = url_sha256.ok_or_else(|| Erro::RespostaInvalida {
            programa: "atualização".to_string(),
            motivo: "checksum SHA-256 da release não informado; instalação bloqueada".to_string(),
        })?;
        comando::capturar("curl", &["-fL", "-o", &destino_sha_str, url_sha256])?;
        verificar_sha256(&destino_str, &destino_sha_str)?;

        // Assinatura: verificada quando o asset .asc existe. Pode ser exigida
        // por política local (RUSTTUBE_REQUIRE_SIGNATURE=1).
        let exigir_assinatura = crate::configuracao::exigir_assinatura_atualizacao();
        match url_asc {
            Some(url_asc) => {
                match comando::capturar("curl", &["-fL", "-o", &destino_asc_str, url_asc]) {
                    Ok(_) => {
                        verificar_assinatura_gpg(&destino_str, &destino_asc_str, exigir_assinatura)?
                    }
                    Err(_) if exigir_assinatura => {
                        return Err(Erro::RespostaInvalida {
                            programa: "atualização".to_string(),
                            motivo:
                                "assinatura .asc não encontrada; instalação bloqueada por política"
                                    .to_string(),
                        });
                    }
                    Err(_) => {}
                }
            }
            None if exigir_assinatura => {
                return Err(Erro::RespostaInvalida {
                    programa: "atualização".to_string(),
                    motivo: "URL de assinatura não informada; instalação bloqueada por política"
                        .to_string(),
                });
            }
            None => {}
        }

        // pkexec atualiza sem desinstalar manualmente.
        comando::capturar("pkexec", &["dpkg", "-i", &destino_str])?;
        Ok(())
    })();

    let _ = std::fs::remove_file(&destino);
    let _ = std::fs::remove_file(&destino_sha);
    let _ = std::fs::remove_file(&destino_asc);
    resultado
}

fn verificar_sha256(arquivo: &str, arquivo_sha256: &str) -> Result<(), Erro> {
    let esperado = std::fs::read_to_string(arquivo_sha256).map_err(|fonte| Erro::Ambiente {
        descricao: format!("ler checksum {}", arquivo_sha256),
        fonte,
    })?;
    let esperado = esperado
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if esperado.len() != 64 || !esperado.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Erro::RespostaInvalida {
            programa: "atualização".to_string(),
            motivo: "checksum SHA-256 inválido".to_string(),
        });
    }

    let saida = comando::capturar("sha256sum", &[arquivo])?;
    let obtido = saida
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    if obtido != esperado {
        return Err(Erro::RespostaInvalida {
            programa: "atualização".to_string(),
            motivo: "checksum SHA-256 não confere; pacote recusado".to_string(),
        });
    }
    Ok(())
}

fn verificar_assinatura_gpg(
    arquivo: &str,
    assinatura: &str,
    obrigatoria: bool,
) -> Result<(), Erro> {
    let disponivel = comando::capturar("gpg", &["--version"]).is_ok();
    if !disponivel {
        return if obrigatoria {
            Err(Erro::RespostaInvalida {
                programa: "atualização".to_string(),
                motivo: "gpg não encontrado; assinatura obrigatória não pôde ser verificada"
                    .to_string(),
            })
        } else {
            Ok(())
        };
    }

    let base = std::env::temp_dir().join(format!("rusttube-gpg-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&base);
    let chave = base.join("pubkey.asc");
    std::fs::write(&chave, CHAVE_PUBLICA_GPG).map_err(|fonte| Erro::Ambiente {
        descricao: "salvar chave pública GPG".to_string(),
        fonte,
    })?;

    let importado = std::process::Command::new("gpg")
        .args([
            "--batch",
            "--no-default-keyring",
            "--keyring",
            "rusttube-updater.kbx",
            "--homedir",
            &base.to_string_lossy(),
            "--import",
            &chave.to_string_lossy(),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|fonte| Erro::FalhaAoExecutar {
            programa: "gpg".to_string(),
            fonte,
        })?;

    if !importado.success() {
        let _ = std::fs::remove_dir_all(&base);
        return Err(Erro::RespostaInvalida {
            programa: "atualização".to_string(),
            motivo: "não foi possível importar a chave pública de assinatura".to_string(),
        });
    }

    let verificado = std::process::Command::new("gpg")
        .args([
            "--batch",
            "--no-default-keyring",
            "--keyring",
            "rusttube-updater.kbx",
            "--homedir",
            &base.to_string_lossy(),
            "--trust-model",
            "always",
            "--verify",
            assinatura,
            arquivo,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|fonte| Erro::FalhaAoExecutar {
            programa: "gpg".to_string(),
            fonte,
        })?;

    let _ = std::fs::remove_dir_all(&base);

    if verificado.success() {
        Ok(())
    } else {
        Err(Erro::RespostaInvalida {
            programa: "atualização".to_string(),
            motivo: "assinatura GPG inválida; pacote recusado".to_string(),
        })
    }
}

fn versao_mais_nova(nova: &str, atual: &str) -> bool {
    fn parse(s: &str) -> (Vec<u32>, Option<String>) {
        let s = s.trim().trim_start_matches('v');
        let (numeros, pre) = match s.split_once('-') {
            Some((n, p)) => (n, Some(p.to_string())),
            None => (s, None),
        };
        let nums = numeros
            .split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>();
        (nums, pre)
    }

    let (n, n_pre) = parse(nova);
    let (a, a_pre) = parse(atual);

    for i in 0..n.len().max(a.len()) {
        let nv = *n.get(i).unwrap_or(&0);
        let av = *a.get(i).unwrap_or(&0);
        if nv > av {
            return true;
        }
        if nv < av {
            return false;
        }
    }

    // Mesma base numérica: release estável vence pré-release.
    matches!((n_pre, a_pre), (None, Some(_)))
}

#[cfg(test)]
mod testes {
    use super::versao_mais_nova;

    #[test]
    fn compara_versoes() {
        assert!(versao_mais_nova("0.2.0", "0.1.0"));
        assert!(versao_mais_nova("0.1.1", "0.1.0"));
        assert!(!versao_mais_nova("0.1.0", "0.1.0"));
        assert!(!versao_mais_nova("0.0.9", "0.1.0"));
        assert!(versao_mais_nova("0.10.0", "0.9.0"));
        assert!(versao_mais_nova("v0.2.0", "0.1.9"));
        assert!(versao_mais_nova("1.0.0", "1.0.0-rc.1"));
        assert!(!versao_mais_nova("1.0.0-rc.1", "1.0.0"));
    }
}

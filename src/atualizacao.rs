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

    Ok(Some(Atualizacao {
        versao_atual: atual,
        versao_nova: tag,
        url,
        asset_deb,
        asset_sha256,
    }))
}

pub fn instalar_deb_verificado(url: &str, url_sha256: Option<&str>) -> Result<(), Erro> {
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
    let destino_str = destino.to_string_lossy().to_string();
    let destino_sha_str = destino_sha.to_string_lossy().to_string();

    let resultado = (|| {
        comando::capturar("curl", &["-fL", "-o", &destino_str, url])?;

        let url_sha256 = url_sha256.ok_or_else(|| Erro::RespostaInvalida {
            programa: "atualização".to_string(),
            motivo: "checksum SHA-256 da release não informado; instalação bloqueada".to_string(),
        })?;
        comando::capturar("curl", &["-fL", "-o", &destino_sha_str, url_sha256])?;
        verificar_sha256(&destino_str, &destino_sha_str)?;

        // pkexec atualiza sem desinstalar manualmente.
        comando::capturar("pkexec", &["dpkg", "-i", &destino_str])?;
        Ok(())
    })();

    let _ = std::fs::remove_file(&destino);
    let _ = std::fs::remove_file(&destino_sha);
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

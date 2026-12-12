use crate::{comando, erro::Erro};

const REPO: &str = "usergabrielXXX/RustTube";
const LATEST_URL: &str = "https://github.com/usergabrielXXX/RustTube/releases/latest";

#[derive(Debug, Clone)]
pub struct Atualizacao {
    pub versao_atual: String,
    pub versao_nova: String,
    pub url: String,
    pub asset_deb: Option<String>,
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
    let asset_deb = Some(format!(
        "https://github.com/{REPO}/releases/download/v{tag}/rusttube_{tag}_amd64.deb"
    ));

    Ok(Some(Atualizacao {
        versao_atual: atual,
        versao_nova: tag,
        url,
        asset_deb,
    }))
}

pub fn instalar_deb(url: &str) -> Result<(), Erro> {
    let destino = std::env::temp_dir().join(format!(
        "rusttube-update-{}-{}.deb",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    ));
    let destino_str = destino.to_string_lossy().to_string();

    let resultado = (|| {
        comando::capturar("curl", &["-fL", "-o", &destino_str, url])?;
        // pkexec atualiza sem desinstalar manualmente.
        comando::capturar("pkexec", &["dpkg", "-i", &destino_str])?;
        Ok(())
    })();

    let _ = std::fs::remove_file(&destino);
    resultado
}

fn versao_mais_nova(nova: &str, atual: &str) -> bool {
    let parse = |s: &str| {
        s.split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    let n = parse(nova);
    let a = parse(atual);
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
    false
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
    }
}

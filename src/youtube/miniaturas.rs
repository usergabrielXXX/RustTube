// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

static CONTADOR_TEMPORARIO: AtomicU64 = AtomicU64::new(0);

/// Devolve o caminho do cache de miniaturas.
pub fn caminho_miniaturas() -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .ok()
        .filter(|diretorio| !diretorio.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|diretorio| !diretorio.trim().is_empty())
                .map(|diretorio| PathBuf::from(diretorio).join(".cache"))
        })
        .unwrap_or_else(std::env::temp_dir);

    base.join("rusttube").join("miniaturas")
}

/// Caminho local da miniatura de um vídeo.
pub fn caminho_miniatura(id: &str) -> PathBuf {
    caminho_miniaturas().join(format!("{}.jpg", identificar(id)))
}

/// Baixa a miniatura para o cache, se ainda não existir.
///
/// Se a imagem principal falhar (alguns vídeos não têm `maxres`), tenta a
/// miniatura padrão do YouTube. Devolve `None` em caso de falha, para a
/// interface usar o cartão neutro.
pub fn baixar_miniatura(url: &str, id: &str) -> Option<PathBuf> {
    baixar_imagem_cache(url, id, true)
}

/// Baixa uma imagem para o cache por id. Quando `fallback_video` é verdadeiro,
/// tenta a miniatura padrão do YouTube em caso de falha.
pub fn baixar_imagem_cache(url: &str, id: &str, fallback_video: bool) -> Option<PathBuf> {
    let destino = caminho_miniatura(id);

    if destino.is_file() {
        return Some(destino);
    }

    let diretorio = caminho_miniaturas();
    criar_diretorio(&diretorio).ok()?;

    let numero = CONTADOR_TEMPORARIO.fetch_add(1, Ordering::Relaxed);
    let temporario = destino.with_extension(format!("jpg.tmp-{}-{numero}", std::process::id()));
    let _ = fs::remove_file(&temporario);

    if baixar(url, &temporario).is_err() {
        let ok = if fallback_video {
            let reserva = format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", identificar(id));
            baixar(&reserva, &temporario).is_ok()
        } else {
            false
        };
        if !ok {
            let _ = fs::remove_file(&temporario);
            return None;
        }
    }

    match fs::rename(&temporario, &destino) {
        Ok(()) => Some(destino),
        Err(_) if destino.is_file() => {
            let _ = fs::remove_file(&temporario);
            Some(destino)
        }
        Err(_) => {
            let _ = fs::remove_file(&temporario);
            None
        }
    }
}

const LIMITE_MINIATURA_BYTES: u64 = 5 * 1024 * 1024;

fn host_permitido_miniatura(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else {
        return false;
    };
    let host = resto
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let host = host.split(':').next().unwrap_or_default();
    host == "i.ytimg.com"
        || host == "yt3.ggpht.com"
        || host == "yt3.googleusercontent.com"
        || host.ends_with(".ytimg.com")
        || host.ends_with(".ggpht.com")
        || host.ends_with(".googleusercontent.com")
}

fn arquivo_imagem_valido(caminho: &Path) -> bool {
    let Ok(metadados) = fs::metadata(caminho) else {
        return false;
    };
    let tamanho = metadados.len();
    if tamanho == 0 || tamanho > LIMITE_MINIATURA_BYTES {
        return false;
    }

    let Ok(bytes) = fs::read(caminho) else {
        return false;
    };
    let jpeg = bytes.starts_with(&[0xFF, 0xD8, 0xFF]);
    let png = bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let webp = bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP";
    let gif = bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a");
    jpeg || png || webp || gif
}

pub(crate) fn baixar(url: &str, destino: &Path) -> Result<(), Erro> {
    if !host_permitido_miniatura(url) {
        return Err(Erro::FalhaAoExecutar {
            programa: "curl".to_string(),
            fonte: std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "host de miniatura não permitido",
            ),
        });
    }
    let destino_str = destino.to_string_lossy().to_string();

    comando::capturar(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "3",
            "--connect-timeout",
            "10",
            "--max-time",
            "30",
            "--max-filesize",
            "5242880",
            "--output",
            destino_str.as_str(),
            url,
        ],
    )?;

    if !arquivo_imagem_valido(destino) {
        let _ = fs::remove_file(destino);
        return Err(Erro::FalhaAoExecutar {
            programa: "curl".to_string(),
            fonte: std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "miniatura baixada inválida ou acima do limite",
            ),
        });
    }

    Ok(())
}

pub(crate) fn criar_diretorio(caminho: &Path) -> Result<(), Erro> {
    match fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(caminho)
    {
        Ok(()) => Ok(()),
        Err(fonte) if fonte.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(fonte) => Err(Erro::Ambiente {
            descricao: format!("o diretório {}", caminho.display()),
            fonte,
        }),
    }
}

pub(crate) fn identificar(id: &str) -> String {
    id.chars()
        .filter(|caractere| {
            caractere.is_ascii_alphanumeric() || *caractere == '-' || *caractere == '_'
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::host_permitido_miniatura;

    #[test]
    fn valida_hosts_de_miniatura() {
        assert!(host_permitido_miniatura(
            "https://i.ytimg.com/vi/abc/mqdefault.jpg"
        ));
        assert!(host_permitido_miniatura("https://yt3.ggpht.com/avatar.jpg"));
        assert!(!host_permitido_miniatura("https://example.com/a.jpg"));
        assert!(!host_permitido_miniatura("http://i.ytimg.com/vi/abc.jpg"));
        assert!(!host_permitido_miniatura("file:///etc/passwd"));
    }
}

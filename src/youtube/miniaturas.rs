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

pub(crate) fn baixar(url: &str, destino: &Path) -> Result<(), Erro> {
    let destino = destino.to_string_lossy().to_string();

    comando::capturar(
        "curl",
        &[
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-time",
            "30",
            "--output",
            destino.as_str(),
            url,
        ],
    )?;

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

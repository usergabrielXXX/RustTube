// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use crate::erro::Erro;
use crate::video::VideoResumo;
use crate::{youtube, ytdlp};

/// Quantidade de cartões exibida na grade da interface (máximo da API: 50).
pub const LIMITE_INTERFACE: usize = 50;

/// Busca vídeos usando a API quando houver chave e caindo para o yt-dlp em
/// qualquer falha (cota, rede ou chave inválida).
pub fn buscar(termo: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    if youtube::configurada() {
        match youtube::buscar(termo, limite) {
            Ok(videos) => return Ok(videos),
            Err(erro) => {
                eprintln!("aviso: API do YouTube indisponível ({erro}); usando yt-dlp");
            }
        }
    }

    ytdlp::buscar(termo, limite)
}

/// Tendências da região padrão. Exige a API configurada.
pub fn tendencias(limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    youtube::em_alta(youtube::REGIAO_PADRAO, None, limite)
}

/// Tendências de uma categoria oficial do YouTube. Exige a API configurada.
#[allow(dead_code)]
pub fn tendencias_categoria(categoria: &str, limite: usize) -> Result<Vec<VideoResumo>, Erro> {
    youtube::em_alta(youtube::REGIAO_PADRAO, Some(categoria), limite)
}

/// Baixa as miniaturas para o cache local, ignorando falhas individuais.
///
/// É chamado em segundo plano, depois de a interface montar os cartões. Baixa
/// em grupos de oito: equilibra velocidade e a quantidade de processos `curl`.
pub fn preparar_miniaturas(videos: &[VideoResumo]) {
    for grupo in videos.chunks(8) {
        std::thread::scope(|escopo| {
            for video in grupo {
                escopo.spawn(move || {
                    if let Some(url) = &video.miniatura {
                        let _ = youtube::baixar_miniatura(url, &video.id);
                    }
                });
            }
        });
    }
}

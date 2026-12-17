// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

pub(super) fn normalizar_qualidade(valor: &str) -> &'static str {
    match valor.trim() {
        "360" => "360",
        "480" => "480",
        "720" => "720",
        "1080" => "1080",
        "1440" => "1440",
        "2160" => "2160",
        "best" => "best",
        _ => "auto",
    }
}

pub(super) fn rotulo_qualidade(qualidade: &str) -> &'static str {
    match qualidade {
        "360" => "Qualidade: 360p",
        "480" => "Qualidade: 480p",
        "720" => "Qualidade: 720p",
        "1080" => "Qualidade: 1080p",
        "1440" => "Qualidade: 1440p",
        "2160" => "Qualidade: 2160p",
        "best" => "Qualidade: melhor disponível",
        _ => "Qualidade: automática (H.264 ≤720p)",
    }
}

pub(super) fn indice_qualidade(qualidade: &str) -> u32 {
    match qualidade {
        "720" => 1,
        "480" => 2,
        "360" => 3,
        "1080" => 4,
        "1440" => 5,
        "2160" => 6,
        "best" => 7,
        _ => 0,
    }
}

#[allow(dead_code)]
pub(super) fn qualidade_do_indice(indice: u32) -> &'static str {
    match indice {
        1 => "720",
        2 => "480",
        3 => "360",
        4 => "1080",
        5 => "1440",
        6 => "2160",
        7 => "best",
        _ => "auto",
    }
}

pub(super) fn rotulo_velocidade(velocidade: f64) -> &'static str {
    VELOCIDADES
        .iter()
        .find(|(valor, _)| (velocidade - *valor).abs() < 0.01)
        .map(|(_, rotulo)| *rotulo)
        .unwrap_or("1x")
}

pub(super) fn indice_velocidade(velocidade: f64) -> u32 {
    let padrao = VELOCIDADES
        .iter()
        .position(|(valor, _)| (*valor - 1.0).abs() < 0.01)
        .unwrap_or(0);
    VELOCIDADES
        .iter()
        .position(|(valor, _)| (velocidade - *valor).abs() < 0.01)
        .unwrap_or(padrao) as u32
}

#[allow(dead_code)]
pub(super) fn velocidade_do_indice(indice: u32) -> f64 {
    VELOCIDADES
        .get(indice as usize)
        .map(|(velocidade, _)| *velocidade)
        .unwrap_or(1.0)
}

pub(super) const VELOCIDADES: [(f64, &str); 8] = [
    (0.25, "0,25x"),
    (0.5, "0,5x"),
    (0.75, "0,75x"),
    (1.0, "1x"),
    (1.25, "1,25x"),
    (1.5, "1,5x"),
    (1.75, "1,75x"),
    (2.0, "2x"),
];

#[cfg(test)]
mod testes {
    use super::{indice_velocidade, rotulo_velocidade, velocidade_do_indice};

    #[test]
    fn velocidades_extras_mapeiam_indice() {
        for (indice, velocidade) in [(0, 0.25), (6, 1.75), (7, 2.0)] {
            assert_eq!(indice_velocidade(velocidade), indice);
            assert_eq!(velocidade_do_indice(indice), velocidade);
        }
        assert_eq!(rotulo_velocidade(0.25), "0,25x");
        assert_eq!(rotulo_velocidade(1.75), "1,75x");
    }
}

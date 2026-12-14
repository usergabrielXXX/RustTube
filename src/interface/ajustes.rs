// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

pub(super) fn normalizar_qualidade(valor: &str) -> &'static str {
    match valor.trim() {
        "360" => "360",
        "480" => "480",
        "720" => "720",
        "1080" => "1080",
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
        "best" => 5,
        _ => 0,
    }
}

pub(super) fn qualidade_do_indice(indice: u32) -> &'static str {
    match indice {
        1 => "720",
        2 => "480",
        3 => "360",
        4 => "1080",
        5 => "best",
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
    VELOCIDADES
        .iter()
        .position(|(valor, _)| (velocidade - *valor).abs() < 0.01)
        .unwrap_or(2) as u32
}

pub(super) fn velocidade_do_indice(indice: u32) -> f64 {
    VELOCIDADES
        .get(indice as usize)
        .map(|(velocidade, _)| *velocidade)
        .unwrap_or(1.0)
}

const VELOCIDADES: [(f64, &str); 6] = [
    (0.5, "0,5x"),
    (0.75, "0,75x"),
    (1.0, "1x"),
    (1.25, "1,25x"),
    (1.5, "1,5x"),
    (2.0, "2x"),
];

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;
use serde_json::json;

#[test]
fn aceita_http_e_https() {
    assert!(validar_url("https://www.youtube.com/watch?v=abc").is_ok());
    assert!(validar_url("http://exemplo.com/video").is_ok());
}

#[test]
fn rejeita_url_sem_esquema() {
    assert!(matches!(
        validar_url("www.youtube.com/watch?v=abc"),
        Err(Erro::ArgumentoInvalido(_))
    ));
    assert!(matches!(
        validar_url("file:///etc/passwd"),
        Err(Erro::ArgumentoInvalido(_))
    ));
}

#[test]
fn sanitiza_nome_de_usuario() {
    assert!(!identificador_usuario().contains('/'));
}

#[test]
fn descreve_comando_com_varios_tipos() {
    assert_eq!(
        descrever(&[json!("set_property"), json!("volume"), json!(50)]),
        "set_property volume 50"
    );
}

#[test]
fn monta_loadfile_com_e_sem_inicio() {
    assert_eq!(
        comando_loadfile("https://exemplo/v", None),
        vec![
            json!("loadfile"),
            json!("https://exemplo/v"),
            json!("replace")
        ]
    );
    assert_eq!(
        comando_loadfile("https://exemplo/v", Some(75.5)),
        vec![
            json!("loadfile"),
            json!("https://exemplo/v"),
            json!("replace"),
            json!("start=75.500")
        ]
    );
    assert_eq!(
        comando_loadfile("https://exemplo/v", Some(-1.0)),
        vec![
            json!("loadfile"),
            json!("https://exemplo/v"),
            json!("replace")
        ]
    );
}

#[test]
fn interpreta_mudanca_de_propriedade() {
    let mut estado = EstadoPlayer::default();
    let mensagem = json!({
        "event": "property-change",
        "name": "time-pos",
        "data": 42.5
    });

    let evento = interpretar_mensagem(&mensagem, &mut estado);

    assert_eq!(estado.posicao, Some(42.5));
    assert_eq!(evento, Some(EventoPlayer::Estado(estado.clone())));
}

#[test]
fn interpreta_media_title_nulo() {
    let mut estado = EstadoPlayer {
        titulo: Some("antigo".to_string()),
        ..EstadoPlayer::default()
    };
    let mensagem = json!({
        "event": "property-change",
        "name": "media-title",
        "data": null
    });

    interpretar_mensagem(&mensagem, &mut estado);

    assert_eq!(estado.titulo, None);
}

#[test]
fn interpreta_fim_e_falha() {
    let mut estado = EstadoPlayer::default();

    let fim = json!({ "event": "end-file", "reason": "eof" });
    assert_eq!(
        interpretar_mensagem(&fim, &mut estado),
        Some(EventoPlayer::Fim)
    );
    assert!(estado.fim);

    let mut estado = EstadoPlayer::default();
    let falha = json!({
        "event": "end-file",
        "reason": "error",
        "error": "HTTP 403"
    });
    match interpretar_mensagem(&falha, &mut estado) {
        Some(EventoPlayer::Falha(msg)) => assert!(msg.starts_with("HTTP 403")),
        outro => panic!("esperava falha, veio: {outro:?}"),
    }
}

#[test]
fn ignora_eventos_desconhecidos() {
    let mut estado = EstadoPlayer::default();
    let mensagem = json!({ "event": "algum-evento-novo", "data": 1 });

    assert_eq!(interpretar_mensagem(&mensagem, &mut estado), None);
}

#[test]
fn normaliza_e_converte_qualidade() {
    assert_eq!(normalizar_qualidade("720"), "720");
    assert_eq!(normalizar_qualidade("best"), "best");
    assert_eq!(normalizar_qualidade("qualquer"), "auto");
    assert!(formato_ytdlp("360").contains("height<=360"));
    assert!(formato_ytdlp("1080").contains("height<=1080"));
    assert_eq!(formato_ytdlp("best"), "bv*+ba/b");
    assert_eq!(formato_ytdlp("auto"), FORMATO_YTDLP);
}

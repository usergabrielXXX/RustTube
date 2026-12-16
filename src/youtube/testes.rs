// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

const LISTA_EXEMPLO: &str = r#"{
        "items": [
            {
                "id": "TR_UpNvqrds",
                "snippet": {
                    "title": "DIREITA ENTRA EM GUERRA CIVIL",
                    "channelTitle": "Desmascarando",
                    "channelId": "UC123",
                    "publishedAt": "2026-12-10T18:19:00Z",
                    "liveBroadcastContent": "none",
                    "thumbnails": {
                        "medium": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/mqdefault.jpg"},
                        "high": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/hqdefault.jpg"},
                        "standard": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/sddefault.jpg"},
                        "maxres": {"url": "https://i.ytimg.com/vi/TR_UpNvqrds/maxresdefault.jpg"}
                    }
                },
                "contentDetails": {
                    "duration": "PT15M16S",
                    "definition": "hd",
                    "caption": "true",
                    "regionRestriction": {"blocked": ["BR", "US"]}
                },
                "status": {"embeddable": false},
                "statistics": {"viewCount": "57000", "commentCount": "321"}
            },
            {
                "id": "ao-vivo",
                "snippet": {
                    "title": "Jornal ao vivo",
                    "channelTitle": "Notícias",
                    "publishedAt": "2026-12-10T20:00:00Z",
                    "liveBroadcastContent": "live"
                },
                "contentDetails": {"duration": "P0D"},
                "liveStreamingDetails": {"concurrentViewers": "8421"},
                "status": {"embeddable": true},
                "statistics": {"viewCount": "1234"}
            }
        ]
    }"#;

const BUSCA_EXEMPLO: &str = r#"{
        "items": [
            {
                "id": {"videoId": "abc123"},
                "snippet": {
                    "title": "Resultado da busca",
                    "channelTitle": "Canal",
                    "publishedAt": "2026-12-10T12:00:00Z",
                    "liveBroadcastContent": "none",
                    "thumbnails": {"high": {"url": "https://exemplo/high.jpg"}}
                }
            },
            {
                "id": {"kind": "youtube#channel"},
                "snippet": {"title": "Canal, não vídeo"}
            }
        ]
    }"#;

#[test]
fn interpreta_lista_completa() {
    let videos = interpretar_lista(&serde_json::from_str(LISTA_EXEMPLO).unwrap()).unwrap();

    assert_eq!(videos.len(), 2);
    assert_eq!(videos[0].id, "TR_UpNvqrds");
    assert_eq!(videos[0].canal.as_deref(), Some("Desmascarando"));
    assert_eq!(videos[0].duracao_segundos, Some(916));
    assert_eq!(videos[0].visualizacoes, Some(57_000));
    assert_eq!(
        videos[0].publicado_em.as_deref(),
        Some("2026-12-10T18:19:00Z")
    );
    assert!(!videos[0].ao_vivo);
    assert_eq!(
        videos[0].miniatura.as_deref(),
        Some("https://i.ytimg.com/vi/TR_UpNvqrds/sddefault.jpg")
    );
    assert_eq!(videos[0].url, "https://www.youtube.com/watch?v=TR_UpNvqrds");
}

#[test]
fn detecta_ao_vivo() {
    let videos = interpretar_lista(&serde_json::from_str(LISTA_EXEMPLO).unwrap()).unwrap();
    let ao_vivo = &videos[1];

    assert!(ao_vivo.ao_vivo);
    assert_eq!(ao_vivo.duracao_segundos, None);
}

#[test]
fn interpreta_metadados_extras() {
    let videos = interpretar_lista(&serde_json::from_str(LISTA_EXEMPLO).unwrap()).unwrap();
    let primeiro = &videos[0];

    assert!(primeiro.hd);
    assert!(primeiro.legendas);
    assert_eq!(primeiro.incorporavel, Some(false));
    assert_eq!(primeiro.contagem_comentarios, Some(321));
    assert_eq!(
        primeiro.restricao_regional.as_deref(),
        Some("Bloqueado em: BR, US")
    );

    let ao_vivo = &videos[1];
    assert_eq!(ao_vivo.espectadores_ao_vivo, Some(8_421));
    assert_eq!(ao_vivo.incorporavel, Some(true));
    assert!(!ao_vivo.hd);
    assert!(!ao_vivo.legendas);
}

#[test]
fn interpreta_busca_e_ignora_canais() {
    let videos = interpretar_busca(&serde_json::from_str(BUSCA_EXEMPLO).unwrap()).unwrap();

    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].id, "abc123");
    assert_eq!(videos[0].titulo, "Resultado da busca");
    assert_eq!(videos[0].duracao_segundos, None);
}

#[test]
fn converte_duracao_iso() {
    assert_eq!(duracao_iso8601("PT13M12S"), Some(792));
    assert_eq!(duracao_iso8601("PT2H34M46S"), Some(9_286));
    assert_eq!(duracao_iso8601("P0D"), Some(0));
    assert_eq!(duracao_iso8601("PT0S"), Some(0));
    assert_eq!(duracao_iso8601("P1DT2H"), Some(93_600));
    assert_eq!(duracao_iso8601("PT"), None);
    assert_eq!(duracao_iso8601("13M12S"), None);
    assert_eq!(duracao_iso8601("PT13X"), None);
}

#[test]
fn reconhece_erro_da_api() {
    let valor: Value = serde_json::from_str(
            r#"{"error":{"code":403,"message":"Quota exceeded","errors":[{"reason":"quotaExceeded"}]}}"#,
        )
        .unwrap();

    let erro = erro_da_api(&valor).expect("deveria reconhecer o erro");

    assert!(matches!(
        erro,
        Erro::ApiYouTube { codigo: 403, ref motivo, .. } if motivo == "quotaExceeded"
    ));
}

#[test]
fn sanitiza_identificador() {
    assert_eq!(identificar("abc-_123"), "abc-_123");
    assert_eq!(identificar("../../etc/passwd"), "etcpasswd");
}

#[test]
fn interpreta_comentarios_com_id_e_respostas() {
    let valor: Value = serde_json::from_str(
        r#"{
            "items": [
                {
                    "snippet": {
                        "totalReplyCount": 2,
                        "topLevelComment": {
                            "id": "c1",
                            "snippet": {
                                "authorDisplayName": "Ana",
                                "textDisplay": "Olá",
                                "likeCount": 3,
                                "publishedAt": "2026-12-10T12:00:00Z"
                            }
                        }
                    }
                }
            ]
        }"#,
    )
    .unwrap();

    let comentarios = interpretar_comentarios(&valor);
    assert_eq!(comentarios.len(), 1);
    assert_eq!(comentarios[0].id.as_deref(), Some("c1"));
    assert_eq!(comentarios[0].autor, "Ana");
    assert_eq!(comentarios[0].texto, "Olá");
    assert_eq!(comentarios[0].curtidas, Some(3));
    assert_eq!(comentarios[0].respostas, Some(2));
}

#[test]
fn interpreta_respostas_de_comentario() {
    let valor: Value = serde_json::from_str(
        r#"{
            "items": [
                {
                    "id": "r1",
                    "snippet": {
                        "authorDisplayName": "Beto",
                        "textDisplay": "Resposta",
                        "likeCount": 1,
                        "publishedAt": "2026-12-10T13:00:00Z"
                    }
                }
            ]
        }"#,
    )
    .unwrap();

    let respostas = interpretar_respostas(&valor);
    assert_eq!(respostas.len(), 1);
    assert_eq!(respostas[0].id.as_deref(), Some("r1"));
    assert_eq!(respostas[0].autor, "Beto");
    assert_eq!(respostas[0].texto, "Resposta");
    assert_eq!(respostas[0].respostas, None);
}

#[test]
fn interpreta_playlists_do_canal() {
    let valor: Value = serde_json::from_str(
        r#"{
            "items": [
                {
                    "id": "PL123",
                    "snippet": {
                        "title": "Minha playlist",
                        "channelTitle": "Canal"
                    },
                    "contentDetails": { "itemCount": 7 }
                }
            ]
        }"#,
    )
    .unwrap();

    let pls = interpretar_playlists(&valor);
    assert_eq!(pls.len(), 1);
    assert_eq!(pls[0].id, "PL123");
    assert_eq!(pls[0].titulo, "Minha playlist");
    assert_eq!(pls[0].quantidade_videos, Some(7));
}

#[test]
fn interpreta_itens_playlist() {
    let valor: Value = serde_json::from_str(
        r#"{
            "items": [
                {
                    "snippet": {
                        "title": "Vídeo na playlist",
                        "channelTitle": "Canal",
                        "resourceId": { "videoId": "vid1" }
                    }
                }
            ]
        }"#,
    )
    .unwrap();

    let videos = interpretar_itens_playlist(&valor).unwrap();
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].id, "vid1");
    assert_eq!(videos[0].titulo, "Vídeo na playlist");
}

#[test]
fn interpreta_miniatura_do_canal() {
    let valor: serde_json::Value = serde_json::from_str(
        r#"{
            "items": [{
                "id": "UC123",
                "snippet": {
                    "title": "Canal de teste",
                    "thumbnails": {"high": {"url": "https://exemplo/canal.jpg"}}
                }
            }]
        }"#,
    )
    .unwrap();
    let canais = interpretar_canais(&valor);
    assert_eq!(canais.len(), 1);
    assert_eq!(canais[0].titulo, "Canal de teste");
    assert_eq!(
        canais[0].miniatura.as_deref(),
        Some("https://exemplo/canal.jpg")
    );
}

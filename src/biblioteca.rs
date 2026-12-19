// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::configuracao;
use crate::erro::Erro;
use crate::video::VideoResumo;

static LOCKS_ARQUIVOS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();

fn bloqueio_arquivo(caminho: &Path) -> Arc<Mutex<()>> {
    let mapa = LOCKS_ARQUIVOS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut mapa = mapa.lock().unwrap_or_else(|poison| poison.into_inner());
    mapa.entry(caminho.to_path_buf())
        .or_insert_with(|| Arc::new(Mutex::new(())))
        .clone()
}

static LOCK_MUTACAO: OnceLock<Mutex<()>> = OnceLock::new();

fn bloquear_mutacao() -> std::sync::MutexGuard<'static, ()> {
    LOCK_MUTACAO
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

static CONTADOR_TMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn arquivo(nome: &str) -> PathBuf {
    configuracao::caminho_configuracao()
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join(nome)
}

/// Posição de reprodução salva para um vídeo do histórico.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PosicaoSalva {
    pub segundos: u64,
    pub duracao: Option<u64>,
}

/// Abaixo deste tempo a posição não é considerada retomável.
pub const MINIMO_RETOMADA_SEGUNDOS: u64 = 5;

/// Posições a menos desta margem do fim não são oferecidas para retomada.
pub const MARGEM_FIM_SEGUNDOS: u64 = 10;

impl PosicaoSalva {
    fn valida(&self) -> bool {
        if self.segundos < MINIMO_RETOMADA_SEGUNDOS {
            return false;
        }
        match self.duracao {
            Some(total) if total > 0 => self.segundos.saturating_add(MARGEM_FIM_SEGUNDOS) < total,
            _ => true,
        }
    }
}

fn posicao_de_item(item: &Value) -> Option<PosicaoSalva> {
    let segundos = item.get("posicao").and_then(Value::as_u64)?;
    let duracao = item
        .get("duracao")
        .and_then(Value::as_u64)
        .filter(|total| *total > 0);
    let posicao = PosicaoSalva { segundos, duracao };
    posicao.valida().then_some(posicao)
}

fn atualizar_posicao_do_item(item: &mut Value, posicao: Option<PosicaoSalva>) -> bool {
    let Some(obj) = item.as_object_mut() else {
        return false;
    };
    let antes = (
        obj.get("posicao").and_then(Value::as_u64),
        obj.get("duracao").and_then(Value::as_u64),
    );
    match posicao.filter(PosicaoSalva::valida) {
        Some(posicao) => {
            obj.insert("posicao".to_string(), json!(posicao.segundos));
            if let Some(total) = posicao.duracao {
                obj.insert("duracao".to_string(), json!(total));
            } else {
                obj.remove("duracao");
            }
        }
        None => {
            obj.remove("posicao");
            obj.remove("duracao");
        }
    }
    let depois = (
        obj.get("posicao").and_then(Value::as_u64),
        obj.get("duracao").and_then(Value::as_u64),
    );
    antes != depois
}

pub fn registrar_historico(video: &VideoResumo) -> Result<(), Erro> {
    let caminho = arquivo("historico.json");
    let _mutacao = bloquear_mutacao();
    let mut itens = carregar_lista(&caminho);
    let anterior = itens
        .iter()
        .find(|v| v.get("id").and_then(Value::as_str) == Some(video.id.as_str()))
        .cloned();
    itens.retain(|v| v.get("id").and_then(Value::as_str) != Some(video.id.as_str()));
    let mut novo = json!({
        "id": video.id,
        "titulo": video.titulo,
        "canal": video.canal,
        "canal_id": video.canal_id,
        "url": video.url,
        "miniatura": video.miniatura,
    });
    // Preserva a posição salva ao reabrir o vídeo; ela só é limpa quando o
    // usuário escolhe começar do início ou quando a reprodução termina.
    if let Some(obj) = novo.as_object_mut() {
        if let Some(total) = video.duracao_segundos {
            obj.insert("duracao".to_string(), json!(total));
        }
        if let Some(views) = video.visualizacoes {
            obj.insert("visualizacoes".to_string(), json!(views));
        }
        if let Some(anterior) = anterior.as_ref() {
            for chave in ["posicao", "duracao"] {
                if let Some(valor) = anterior.get(chave) {
                    obj.insert(chave.to_string(), valor.clone());
                }
            }
            if !obj.contains_key("visualizacoes") {
                if let Some(valor) = anterior.get("visualizacoes") {
                    obj.insert("visualizacoes".to_string(), valor.clone());
                }
            }
        }
    }
    itens.insert(0, novo);
    itens.truncate(200);
    salvar_lista(&caminho, &itens)
}

pub fn carregar_historico() -> Vec<VideoResumo> {
    carregar_lista(&arquivo("historico.json"))
        .into_iter()
        .filter_map(item_para_video)
        .collect()
}

fn remover_id_da_lista(itens: &mut Vec<Value>, id: &str) -> bool {
    let antes = itens.len();
    itens.retain(|v| v.get("id").and_then(Value::as_str) != Some(id));
    itens.len() < antes
}

/// Remove um vídeo do histórico. Retorna `true` quando havia algo a remover.
pub fn remover_historico(id: &str) -> Result<bool, Erro> {
    let caminho = arquivo("historico.json");
    let mut removido = false;
    modificar_lista(&caminho, |itens| {
        removido = remover_id_da_lista(itens, id);
    })?;
    Ok(removido)
}

/// Apaga todo o histórico (posições salvas incluídas).
pub fn limpar_historico() -> Result<(), Erro> {
    modificar_lista(&arquivo("historico.json"), |itens| itens.clear())
}

/// Posição salva de um vídeo, se houver e ainda valer para retomada.
pub fn posicao_video(id: &str) -> Option<PosicaoSalva> {
    carregar_lista(&arquivo("historico.json"))
        .iter()
        .find(|v| v.get("id").and_then(Value::as_str) == Some(id))
        .and_then(posicao_de_item)
}

/// Posições válidas de todos os vídeos do histórico, por ID.
pub fn posicoes_videos() -> std::collections::HashMap<String, PosicaoSalva> {
    carregar_lista(&arquivo("historico.json"))
        .into_iter()
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_str)?.to_string();
            let posicao = posicao_de_item(&item)?;
            Some((id, posicao))
        })
        .collect()
}

fn alterar_posicao_no_historico(id: &str, posicao: Option<PosicaoSalva>) -> Result<(), Erro> {
    let caminho = arquivo("historico.json");
    let _mutacao = bloquear_mutacao();
    let mut itens = carregar_lista(&caminho);
    let mut mudou = false;
    for item in &mut itens {
        if item.get("id").and_then(Value::as_str) == Some(id) {
            mudou = atualizar_posicao_do_item(item, posicao);
            break;
        }
    }
    if mudou {
        salvar_lista(&caminho, &itens)?;
    }
    Ok(())
}

/// Salva a posição atual de um vídeo do histórico.
///
/// Posições inválidas (muito perto do início ou do fim) limpam a marcação.
pub fn salvar_posicao_video(id: &str, posicao: u64, duracao: Option<u64>) -> Result<(), Erro> {
    let duracao = duracao.filter(|total| *total > 0);
    alterar_posicao_no_historico(
        id,
        Some(PosicaoSalva {
            segundos: posicao,
            duracao,
        }),
    )
}

/// Remove a posição salva de um vídeo do histórico.
pub fn limpar_posicao_video(id: &str) -> Result<(), Erro> {
    alterar_posicao_no_historico(id, None)
}

/// Quantidade máxima de vídeos na fila manual ("Assistir depois").
pub const LIMITE_FILA: usize = 100;

/// Insere um vídeo no fim da fila se ainda não estiver presente.
///
/// Retorna `false` quando o vídeo já estava na fila ou quando o limite foi
/// atingido.
pub fn fila_adicionar(fila: &mut Vec<VideoResumo>, video: VideoResumo) -> bool {
    if fila.len() >= LIMITE_FILA || fila.iter().any(|v| v.id == video.id) {
        return false;
    }
    fila.push(video);
    true
}

/// Remove um vídeo da fila manual; retorna `true` se ele estava na fila.
pub fn fila_remover(fila: &mut Vec<VideoResumo>, id: &str) -> bool {
    let antes = fila.len();
    fila.retain(|v| v.id != id);
    fila.len() != antes
}

/// Move um vídeo uma posição para cima ou para baixo na fila.
///
/// Retorna `false` quando o vídeo não está na fila ou já está no extremo.
pub fn fila_mover(fila: &mut [VideoResumo], id: &str, para_cima: bool) -> bool {
    let Some(posicao) = fila.iter().position(|v| v.id == id) else {
        return false;
    };
    let destino = if para_cima {
        match posicao.checked_sub(1) {
            Some(indice) => indice,
            None => return false,
        }
    } else {
        let proximo = posicao + 1;
        if proximo >= fila.len() {
            return false;
        }
        proximo
    };
    fila.swap(posicao, destino);
    true
}

/// Carrega a fila manual ("Assistir depois") salva em `fila.json`.
pub fn carregar_fila() -> Vec<VideoResumo> {
    let mut vistos = std::collections::HashSet::new();
    carregar_lista(&arquivo("fila.json"))
        .into_iter()
        .filter_map(|valor| video_do_cache(&valor))
        .filter(|video| vistos.insert(video.id.clone()))
        .take(LIMITE_FILA)
        .collect()
}

/// Salva a fila manual ("Assistir depois") em `fila.json`.
pub fn salvar_fila(videos: &[VideoResumo]) -> Result<(), Erro> {
    let valores: Vec<Value> = videos
        .iter()
        .take(LIMITE_FILA)
        .map(video_para_cache)
        .collect();
    salvar_lista(&arquivo("fila.json"), &valores)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inscricao {
    pub id: String,
    pub nome: String,
    pub feed: String,
    pub avatar: Option<String>,
}

impl Inscricao {
    pub fn feed_do_canal(id: &str) -> String {
        format!("https://www.youtube.com/feeds/videos.xml?channel_id={id}")
    }

    fn de_valor(v: &Value) -> Option<Self> {
        if let Some(feed) = v.as_str() {
            let feed = feed.trim().to_string();
            if feed.is_empty() {
                return None;
            }
            let id = extrair_parametro(&feed, "channel_id").unwrap_or_else(|| feed.clone());
            let nome = if id == feed {
                "Canal inscrito".to_string()
            } else {
                format!("Canal {id}")
            };
            return Some(Self {
                id,
                nome,
                feed,
                avatar: None,
            });
        }
        let obj = v.as_object()?;
        let feed = obj.get("feed").and_then(Value::as_str)?.trim().to_string();
        if feed.is_empty() {
            return None;
        }
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| extrair_parametro(&feed, "channel_id"))
            .unwrap_or_else(|| feed.clone());
        let nome = obj
            .get("nome")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if id == feed {
                    "Canal inscrito".to_string()
                } else {
                    format!("Canal {id}")
                }
            });
        let avatar = obj
            .get("avatar")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Some(Self {
            id,
            nome,
            feed,
            avatar,
        })
    }

    fn para_valor(&self) -> Value {
        json!({
            "id": self.id,
            "nome": self.nome,
            "feed": self.feed,
            "avatar": self.avatar,
        })
    }
}

#[cfg(test)]
mod testes {
    use serde_json::{json, Value};

    use super::{
        atualizar_posicao_do_item, fila_adicionar, fila_mover, fila_remover,
        interpretar_cache_inscricoes, item_para_video, normalizar_url_feed_rss,
        ordenar_e_limitar_videos, posicao_de_item, remover_id_da_lista, video_do_cache,
        video_para_cache, Inscricao, PosicaoSalva, VideoResumo, CACHE_INSCRICOES_SEGUNDOS,
        LIMITE_FILA, LIMITE_VIDEOS_INSCRICOES, MARGEM_FIM_SEGUNDOS, MINIMO_RETOMADA_SEGUNDOS,
    };

    #[test]
    fn aceita_feed_rss_valido_do_youtube() {
        let url = "https://www.youtube.com/feeds/videos.xml?channel_id=UC123_abc-DEF";
        assert_eq!(normalizar_url_feed_rss(url).unwrap(), url);
    }

    #[test]
    fn rejeita_urls_de_feed_invalidas() {
        let invalidas = [
            "",
            "file:///etc/passwd",
            "http://localhost/feeds/videos.xml?channel_id=UC123",
            "http://127.0.0.1/feeds/videos.xml?channel_id=UC123",
            "https://example.com/feeds/videos.xml?channel_id=UC123",
            "https://user@www.youtube.com/feeds/videos.xml?channel_id=UC123",
            "ftp://www.youtube.com/feeds/videos.xml?channel_id=UC123",
            "https://www.youtube.com/watch?v=abc",
            "https://www.youtube.com/feeds/videos.xml?playlist_id=PL123",
            "https://www.youtube.com/feeds/videos.xml?channel_id=../etc/passwd",
        ];
        for url in invalidas {
            assert!(
                normalizar_url_feed_rss(url).is_err(),
                "deveria rejeitar: {url}"
            );
        }
    }

    #[test]
    fn parse_atom_le_entrada_valida() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns:yt="http://www.youtube.com/xml/schemas/2015" xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <yt:videoId>abc123</yt:videoId>
    <yt:channelId>UCXYZ</yt:channelId>
    <title>Vídeo &amp; teste</title>
    <author><name>Canal Áçênto</name></author>
    <published>2026-01-02T03:04:05+00:00</published>
  </entry>
</feed>"#;
        let videos = super::parse_atom(xml);
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].id, "abc123");
        assert_eq!(videos[0].titulo, "Vídeo & teste");
        assert_eq!(videos[0].canal.as_deref(), Some("Canal Áçênto"));
        assert_eq!(videos[0].canal_id.as_deref(), Some("UCXYZ"));
        assert_eq!(
            videos[0].publicado_em.as_deref(),
            Some("2026-01-02T03:04:05+00:00")
        );
    }

    #[test]
    fn parse_atom_ignora_entrada_sem_id_e_xml_invalido() {
        let sem_id = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>Sem id</title></entry></feed>"#;
        assert!(super::parse_atom(sem_id).is_empty());
        assert!(super::parse_atom("<feed><entry>").is_empty());
        assert!(super::parse_atom("").is_empty());
    }

    #[test]
    fn nome_do_feed_xml_usa_autor() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom"><author><name>Meu Canal</name></author></feed>"#;
        assert_eq!(super::nome_do_feed_xml(xml).as_deref(), Some("Meu Canal"));
    }

    fn video_teste(id: &str, publicado_em: Option<&str>) -> VideoResumo {
        VideoResumo {
            id: id.to_string(),
            titulo: format!("Vídeo {id}"),
            canal: Some("Canal".to_string()),
            canal_id: Some("UC1".to_string()),
            duracao_segundos: None,
            visualizacoes: None,
            publicado_em: publicado_em.map(str::to_string),
            ao_vivo: false,
            url: VideoResumo::url_do_id(id),
            miniatura: Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")),
            descricao: None,
            curtidas: None,
            contagem_comentarios: None,
            legendas: false,
            hd: false,
            incorporavel: None,
            espectadores_ao_vivo: None,
            restricao_regional: None,
            idioma: None,
            licenca: None,
            categoria_id: None,
            conteudo_sintetico: None,
        }
    }

    fn cache_teste(atualizado_em: u64, feeds: &[&str], videos: &[VideoResumo]) -> String {
        let valor = json!({
            "atualizado_em": atualizado_em,
            "feeds": feeds,
            "videos": videos.iter().map(video_para_cache).collect::<Vec<_>>(),
        });
        valor.to_string()
    }

    #[test]
    fn feed_do_canal_usa_id() {
        assert_eq!(
            Inscricao::feed_do_canal("UC123"),
            "https://www.youtube.com/feeds/videos.xml?channel_id=UC123"
        );
    }

    #[test]
    fn cache_de_inscricoes_valido_e_devolvido() {
        let feeds = vec!["feed-a".to_string(), "feed-b".to_string()];
        let videos = vec![video_teste("abc", Some("2026-12-16T12:00:00+00:00"))];
        let texto = cache_teste(1_000, &["feed-a", "feed-b"], &videos);
        let lidos = interpretar_cache_inscricoes(&texto, &feeds, 1_000 + 30).unwrap();
        assert_eq!(lidos, videos);

        // Exatamente no limite de validade ainda é considerado válido.
        let lidos = interpretar_cache_inscricoes(&texto, &feeds, 1_000 + CACHE_INSCRICOES_SEGUNDOS);
        assert!(lidos.is_some());
    }

    #[test]
    fn cache_de_inscricoes_expirado_e_ignorado() {
        let feeds = vec!["feed-a".to_string()];
        let videos = vec![video_teste("abc", Some("2026-12-16T12:00:00+00:00"))];
        let texto = cache_teste(1_000, &["feed-a"], &videos);
        assert!(interpretar_cache_inscricoes(
            &texto,
            &feeds,
            1_000 + CACHE_INSCRICOES_SEGUNDOS + 1
        )
        .is_none());
    }

    #[test]
    fn cache_de_inscricoes_com_feeds_diferentes_e_ignorado() {
        let videos = vec![video_teste("abc", Some("2026-12-16T12:00:00+00:00"))];
        let texto = cache_teste(1_000, &["feed-a"], &videos);
        let outros_feeds = vec!["feed-b".to_string()];
        assert!(interpretar_cache_inscricoes(&texto, &outros_feeds, 1_100).is_none());
        assert!(interpretar_cache_inscricoes("outro", &["feed-a".to_string()], 1_100).is_none());
        assert!(interpretar_cache_inscricoes("{}", &["feed-a".to_string()], 1_100).is_none());
    }

    #[test]
    fn video_roundtrip_no_cache_preserva_campos() {
        let original = VideoResumo {
            id: "abc123".to_string(),
            titulo: "Título".to_string(),
            canal: Some("Canal".to_string()),
            canal_id: Some("UC123".to_string()),
            duracao_segundos: Some(180),
            visualizacoes: Some(1_234),
            publicado_em: Some("2026-12-16T12:00:00+00:00".to_string()),
            ao_vivo: true,
            url: "https://www.youtube.com/watch?v=abc123".to_string(),
            miniatura: Some("https://i.ytimg.com/vi/abc123/mqdefault.jpg".to_string()),
            descricao: Some("Descrição".to_string()),
            curtidas: Some(56),
            contagem_comentarios: Some(7),
            legendas: true,
            hd: true,
            incorporavel: Some(false),
            espectadores_ao_vivo: Some(42),
            restricao_regional: Some("BR".to_string()),
            idioma: Some("pt".to_string()),
            licenca: Some("youtube".to_string()),
            categoria_id: Some("22".to_string()),
            conteudo_sintetico: Some(false),
        };
        let valor: Value = video_para_cache(&original);
        assert_eq!(video_do_cache(&valor), Some(original));
    }

    #[test]
    fn posicao_salva_valida_limites() {
        let inicio = MINIMO_RETOMADA_SEGUNDOS;
        let duracao = 300;
        let valido = json!({ "id": "a", "posicao": inicio, "duracao": duracao });
        assert_eq!(
            posicao_de_item(&valido),
            Some(PosicaoSalva {
                segundos: inicio,
                duracao: Some(duracao)
            })
        );

        let curto = json!({ "id": "a", "posicao": inicio - 1, "duracao": duracao });
        assert!(posicao_de_item(&curto).is_none());

        let perto_do_fim = json!({
            "id": "a",
            "posicao": duracao - MARGEM_FIM_SEGUNDOS,
            "duracao": duracao
        });
        assert!(posicao_de_item(&perto_do_fim).is_none());

        let sem_duracao = json!({ "id": "a", "posicao": 42 });
        assert_eq!(
            posicao_de_item(&sem_duracao),
            Some(PosicaoSalva {
                segundos: 42,
                duracao: None
            })
        );
    }

    #[test]
    fn atualizar_posicao_do_item_salva_e_remove() {
        let mut item = json!({ "id": "abc", "titulo": "Vídeo" });
        let posicao = Some(PosicaoSalva {
            segundos: 90,
            duracao: Some(600),
        });
        assert!(atualizar_posicao_do_item(&mut item, posicao));
        assert_eq!(item.get("posicao").and_then(Value::as_u64), Some(90));
        assert_eq!(item.get("duracao").and_then(Value::as_u64), Some(600));

        // Sem mudança não grava de novo.
        assert!(!atualizar_posicao_do_item(&mut item, posicao));

        // Posição inválida ou None limpa os campos.
        assert!(atualizar_posicao_do_item(&mut item, None));
        assert!(item.get("posicao").is_none());
        assert!(item.get("duracao").is_none());

        assert!(!atualizar_posicao_do_item(&mut item, None));
    }

    #[test]
    fn fila_adicionar_evita_duplicatas_e_respeita_limite() {
        let mut fila = Vec::new();
        assert!(fila_adicionar(&mut fila, video_teste("a", None)));
        assert!(!fila_adicionar(&mut fila, video_teste("a", None)));
        assert_eq!(fila.len(), 1);

        for i in 1..LIMITE_FILA {
            assert!(fila_adicionar(
                &mut fila,
                video_teste(&format!("v{i:03}"), None)
            ));
        }
        assert_eq!(fila.len(), LIMITE_FILA);
        assert!(!fila_adicionar(&mut fila, video_teste("extra", None)));
    }

    #[test]
    fn fila_remover_e_mover_respeitam_extremos() {
        let mut fila = vec![
            video_teste("a", None),
            video_teste("b", None),
            video_teste("c", None),
        ];
        assert!(!fila_mover(&mut fila, "a", true));
        assert!(!fila_mover(&mut fila, "c", false));
        assert!(!fila_mover(&mut fila, "inexistente", true));

        assert!(fila_mover(&mut fila, "b", true));
        let ids: Vec<&str> = fila.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["b", "a", "c"]);

        assert!(fila_mover(&mut fila, "b", false));
        let ids: Vec<&str> = fila.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);

        assert!(!fila_remover(&mut fila, "inexistente"));
        assert!(fila_remover(&mut fila, "b"));
        let ids: Vec<&str> = fila.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["a", "c"]);
    }

    #[test]
    fn ordenar_e_limitar_videos_ordena_por_data_e_respeita_limite() {
        let mut videos = Vec::new();
        for i in 0..(LIMITE_VIDEOS_INSCRICOES + 5) {
            videos.push(video_teste(
                &format!("v{i:03}"),
                Some(&format!("2026-12-16T12:{i:02}:00+00:00")),
            ));
        }
        videos.push(video_teste("sem-data", None));
        let ordenados = ordenar_e_limitar_videos(videos);
        assert_eq!(ordenados.len(), LIMITE_VIDEOS_INSCRICOES);
        let primeira = ordenados[0].publicado_em.as_deref().unwrap();
        assert!(primeira.starts_with("2026-12-16T12:"));
        assert!(ordenados
            .windows(2)
            .all(|par| par[0].publicado_em >= par[1].publicado_em));
    }

    #[test]
    fn migra_inscricao_antiga_em_string() {
        let feed = Inscricao::feed_do_canal("UC123");
        let inscricao = Inscricao::de_valor(&json!(feed)).unwrap();
        assert_eq!(inscricao.id, "UC123");
        assert_eq!(inscricao.nome, "Canal UC123");
        assert_eq!(inscricao.feed, feed);
        assert_eq!(inscricao.avatar, None);
    }

    #[test]
    fn migra_inscricao_objeto_sem_id_ou_nome() {
        let feed = Inscricao::feed_do_canal("UC456");
        let inscricao = Inscricao::de_valor(&json!({ "feed": feed })).unwrap();
        assert_eq!(inscricao.id, "UC456");
        assert_eq!(inscricao.nome, "Canal UC456");
    }

    #[test]
    fn le_inscricao_objeto_completo() {
        let valor = json!({
            "id": "UC789",
            "nome": "Canal Legal",
            "feed": Inscricao::feed_do_canal("UC789"),
            "avatar": "https://yt3.ggpht.com/avatar",
        });
        let inscricao = Inscricao::de_valor(&valor).unwrap();
        assert_eq!(inscricao.id, "UC789");
        assert_eq!(inscricao.nome, "Canal Legal");
        assert_eq!(
            inscricao.avatar.as_deref(),
            Some("https://yt3.ggpht.com/avatar")
        );
    }

    #[test]
    fn rejeita_inscricoes_invalidas() {
        for valor in [
            json!(""),
            json!("   "),
            json!({}),
            json!({ "feed": "" }),
            json!({ "id": "UC123" }),
        ] {
            assert!(
                Inscricao::de_valor(&valor).is_none(),
                "deveria rejeitar: {valor}"
            );
        }
    }

    #[test]
    fn remove_apenas_o_id_solicitado_do_historico() {
        let mut itens = vec![
            json!({ "id": "a", "titulo": "A" }),
            json!({ "id": "b", "titulo": "B" }),
            json!({ "id": "c", "titulo": "C" }),
        ];
        assert!(remover_id_da_lista(&mut itens, "b"));
        let ids: Vec<&str> = itens
            .iter()
            .map(|v| v.get("id").and_then(Value::as_str).unwrap())
            .collect();
        assert_eq!(ids, ["a", "c"]);
        assert!(!remover_id_da_lista(&mut itens, "inexistente"));
        assert_eq!(itens.len(), 2);
    }

    #[test]
    fn historico_preserva_o_id_do_canal() {
        let valor = json!({
            "id": "v1",
            "titulo": "Vídeo",
            "canal": "Canal",
            "canal_id": "UC123",
            "url": "https://www.youtube.com/watch?v=v1",
        });
        let video = item_para_video(valor).unwrap();
        assert_eq!(video.canal_id.as_deref(), Some("UC123"));
    }
}

fn extrair_parametro(url: &str, nome: &str) -> Option<String> {
    let consulta = url.split('?').nth(1).unwrap_or(url);
    for par in consulta.split('&') {
        let mut partes = par.splitn(2, '=');
        let chave = partes.next().unwrap_or_default();
        let valor = partes.next().unwrap_or_default();
        if chave == nome && !valor.trim().is_empty() {
            return Some(valor.trim().to_string());
        }
    }
    None
}

fn carregar_inscricoes_raw() -> Vec<Inscricao> {
    carregar_lista(&arquivo("inscricoes.json"))
        .into_iter()
        .filter_map(|v| Inscricao::de_valor(&v))
        .collect()
}

fn salvar_inscricoes(itens: &[Inscricao]) -> Result<(), Erro> {
    let valores: Vec<Value> = itens.iter().map(Inscricao::para_valor).collect();
    salvar_lista(&arquivo("inscricoes.json"), &valores)
}

pub fn listar_inscricoes() -> Vec<Inscricao> {
    carregar_inscricoes_raw()
}

pub fn esta_inscrito(id: &str) -> bool {
    carregar_inscricoes_raw().iter().any(|i| i.id == id)
}

/// Quantidade máxima de buscas recentes guardadas para o autocomplete.
pub const MAX_BUSCAS: usize = 10;

/// Buscas recentes, da mais nova para a mais antiga.
pub fn carregar_buscas() -> Vec<String> {
    carregar_lista(&arquivo("buscas.json"))
        .into_iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .map(|termo| termo.trim().to_string())
        .filter(|termo| !termo.is_empty())
        .take(MAX_BUSCAS)
        .collect()
}

/// Registra uma busca no histórico local do autocomplete.
///
/// A comparação ignora maiúsculas/minúsculas, então repetir a mesma pesquisa
/// apenas a move para o topo em vez de duplicar.
pub fn registrar_busca(termo: &str) -> Result<(), Erro> {
    let termo = termo.trim();
    if termo.is_empty() || termo.chars().count() > 200 {
        return Ok(());
    }

    let caminho = arquivo("buscas.json");
    let termo = termo.to_string();
    modificar_lista(&caminho, |itens| {
        itens.retain(|v| {
            v.as_str()
                .map(|existente| !existente.eq_ignore_ascii_case(&termo))
                .unwrap_or(true)
        });
        itens.insert(0, Value::String(termo.clone()));
        itens.truncate(MAX_BUSCAS);
    })
}

/// Remove uma busca do histórico local do autocomplete.
pub fn remover_busca(termo: &str) -> Result<(), Erro> {
    let caminho = arquivo("buscas.json");
    let termo = termo.to_string();
    modificar_lista(&caminho, |itens| {
        itens.retain(|v| v.as_str() != Some(termo.as_str()));
    })
}

fn validar_host_feed_youtube(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "www.youtube.com" | "youtube.com" | "m.youtube.com"
    )
}

fn valor_query<'a>(query: &'a str, nome: &str) -> Option<&'a str> {
    for par in query.split('&') {
        let mut partes = par.splitn(2, '=');
        let chave = partes.next().unwrap_or_default();
        let valor = partes.next().unwrap_or_default();
        if chave == nome {
            return Some(valor);
        }
    }
    None
}

fn id_canal_valido(id: &str) -> bool {
    let id = id.trim();
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn normalizar_url_feed_rss(url: &str) -> Result<String, Erro> {
    let url = url.trim();
    if url.is_empty() {
        return Err(Erro::ArgumentoInvalido(
            "Informe a URL do feed RSS do canal.".to_string(),
        ));
    }
    if url.chars().any(char::is_control) {
        return Err(Erro::ArgumentoInvalido(
            "A URL do feed RSS contém caracteres inválidos.".to_string(),
        ));
    }
    if url.contains('@') {
        return Err(Erro::ArgumentoInvalido(
            "URL de feed RSS inválida: credenciais embutidas não são permitidas.".to_string(),
        ));
    }

    let sem_esquema = url
        .strip_prefix("https://")
        .ok_or_else(|| Erro::ArgumentoInvalido("Use um feed RSS HTTPS do YouTube.".to_string()))?;

    let (autoridade, resto) = sem_esquema
        .split_once('/')
        .ok_or_else(|| Erro::ArgumentoInvalido("URL de feed RSS inválida.".to_string()))?;
    if autoridade.is_empty() || autoridade.contains('@') || autoridade.contains(':') {
        return Err(Erro::ArgumentoInvalido(
            "URL de feed RSS inválida.".to_string(),
        ));
    }
    if !validar_host_feed_youtube(autoridade) {
        return Err(Erro::ArgumentoInvalido(
            "Apenas feeds RSS do YouTube são permitidos.".to_string(),
        ));
    }

    let (caminho, query) = resto
        .split_once('?')
        .ok_or_else(|| Erro::ArgumentoInvalido("URL de feed RSS inválida.".to_string()))?;
    if caminho != "feeds/videos.xml" {
        return Err(Erro::ArgumentoInvalido(
            "Use a URL de feed de vídeos de canal do YouTube.".to_string(),
        ));
    }

    let channel_id = valor_query(query, "channel_id").ok_or_else(|| {
        Erro::ArgumentoInvalido("O feed RSS precisa conter channel_id.".to_string())
    })?;
    if !id_canal_valido(channel_id) {
        return Err(Erro::ArgumentoInvalido(
            "O channel_id do feed RSS é inválido.".to_string(),
        ));
    }

    Ok(format!(
        "https://www.youtube.com/feeds/videos.xml?channel_id={channel_id}"
    ))
}

pub fn adicionar_inscricao_feed(url: &str) -> Result<Inscricao, Erro> {
    let url = normalizar_url_feed_rss(url)?;
    let _mutacao = bloquear_mutacao();
    let mut itens = carregar_inscricoes_raw();
    if let Some(existente) = itens.iter().find(|i| i.feed == url || i.id == url).cloned() {
        return Ok(existente);
    }
    let id = extrair_parametro(&url, "channel_id").unwrap_or_else(|| url.clone());
    let inscricao = Inscricao {
        nome: if id == url {
            "Canal inscrito".to_string()
        } else {
            format!("Canal {id}")
        },
        id,
        feed: url,
        avatar: None,
    };
    itens.insert(0, inscricao.clone());
    salvar_inscricoes(&itens)?;
    invalidar_cache_inscricoes();
    Ok(inscricao)
}

pub fn adicionar_inscricao_canal(
    id: &str,
    nome: &str,
    avatar: Option<&str>,
) -> Result<Inscricao, Erro> {
    let id = id.trim().to_string();
    if id.is_empty() {
        return Err(Erro::ArgumentoInvalido(
            "Nenhum canal selecionado.".to_string(),
        ));
    }
    let _mutacao = bloquear_mutacao();
    let mut itens = carregar_inscricoes_raw();
    if let Some(existente) = itens.iter_mut().find(|i| i.id == id) {
        if !nome.trim().is_empty() {
            existente.nome = nome.trim().to_string();
        }
        if let Some(a) = avatar.map(str::trim).filter(|s| !s.is_empty()) {
            existente.avatar = Some(a.to_string());
        }
        let existente = existente.clone();
        salvar_inscricoes(&itens)?;
        invalidar_cache_inscricoes();
        return Ok(existente);
    }
    let inscricao = Inscricao {
        feed: Inscricao::feed_do_canal(&id),
        nome: if nome.trim().is_empty() {
            format!("Canal {id}")
        } else {
            nome.trim().to_string()
        },
        id,
        avatar: avatar
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    };
    itens.insert(0, inscricao.clone());
    salvar_inscricoes(&itens)?;
    invalidar_cache_inscricoes();
    Ok(inscricao)
}

pub fn remover_inscricao(chave: &str) -> Result<(), Erro> {
    let _mutacao = bloquear_mutacao();
    let mut itens = carregar_inscricoes_raw();
    itens.retain(|i| i.id != chave && i.feed != chave);
    salvar_inscricoes(&itens)?;
    invalidar_cache_inscricoes();
    Ok(())
}

/// Atualiza nome/avatar de uma inscrição existente. Devolve `true` se algo
/// mudou e o arquivo foi regravado.
pub fn atualizar_info_inscricao(id: &str, nome: &str, avatar: Option<&str>) -> Result<bool, Erro> {
    let _mutacao = bloquear_mutacao();
    let mut itens = carregar_inscricoes_raw();
    let Some(inscricao) = itens.iter_mut().find(|i| i.id == id) else {
        return Ok(false);
    };
    let mut mudou = false;

    let nome = nome.trim();
    if !nome.is_empty() && inscricao.nome != nome {
        inscricao.nome = nome.to_string();
        mudou = true;
    }
    if let Some(url) = avatar.map(str::trim).filter(|s| !s.is_empty()) {
        if inscricao.avatar.as_deref() != Some(url) {
            inscricao.avatar = Some(url.to_string());
            mudou = true;
        }
    }

    if mudou {
        salvar_inscricoes(&itens)?;
    }
    Ok(mudou)
}

/// Extrai o nome do canal a partir do feed RSS, como alternativa quando a API
/// não está configurada ou falha.
pub fn nome_do_feed(url: &str) -> Option<String> {
    let url = normalizar_url_feed_rss(url).ok()?;
    let corpo = crate::comando::capturar_limitado(
        "curl",
        &[
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "3",
            "--max-time",
            "15",
            "--max-filesize",
            "4194304",
            &url,
        ],
        crate::comando::LIMITE_SAIDA_REDE,
    )
    .ok()?;
    nome_do_feed_xml(&corpo)
}

fn nome_do_feed_xml(xml: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let feed = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "feed")?;
    let nome = feed
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "author")
        .and_then(|autor| texto_xml(autor, "name"))
        .or_else(|| {
            feed.children()
                .find(|n| n.is_element() && n.tag_name().name() == "title")
                .and_then(|n| n.text())
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        })?;
    let nome = nome.trim();
    if nome.is_empty() || nome.eq_ignore_ascii_case("YouTube") {
        None
    } else {
        Some(nome.to_string())
    }
}

pub fn videos_de_feed(feed: &str) -> Result<Vec<VideoResumo>, Erro> {
    carregar_feed_rss(feed)
}

/// Quantidade máxima de vídeos exibida no feed agregado das inscrições.
pub const LIMITE_VIDEOS_INSCRICOES: usize = 100;

/// Tempo de validade do cache do feed agregado (segundos).
pub const CACHE_INSCRICOES_SEGUNDOS: u64 = 300;

/// Quantos feeds RSS são baixados em paralelo por lote.
const FEEDS_PARALELOS: usize = 6;

const ARQUIVO_CACHE_INSCRICOES: &str = "inscricoes-videos.json";

fn arquivo_cache(nome: &str) -> PathBuf {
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
    base.join("rusttube").join(nome)
}

fn unix_agora() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duracao| duracao.as_secs())
        .unwrap_or(0)
}

fn invalidar_cache_inscricoes() {
    let _ = fs::remove_file(arquivo_cache(ARQUIVO_CACHE_INSCRICOES));
}

fn ordenar_e_limitar_videos(mut videos: Vec<VideoResumo>) -> Vec<VideoResumo> {
    videos.sort_by(|a, b| b.publicado_em.cmp(&a.publicado_em));
    videos.truncate(LIMITE_VIDEOS_INSCRICOES);
    videos
}

fn video_para_cache(video: &VideoResumo) -> Value {
    json!({
        "id": video.id,
        "titulo": video.titulo,
        "canal": video.canal,
        "canal_id": video.canal_id,
        "duracao_segundos": video.duracao_segundos,
        "visualizacoes": video.visualizacoes,
        "publicado_em": video.publicado_em,
        "ao_vivo": video.ao_vivo,
        "url": video.url,
        "miniatura": video.miniatura,
        "descricao": video.descricao,
        "curtidas": video.curtidas,
        "contagem_comentarios": video.contagem_comentarios,
        "legendas": video.legendas,
        "hd": video.hd,
        "incorporavel": video.incorporavel,
        "espectadores_ao_vivo": video.espectadores_ao_vivo,
        "restricao_regional": video.restricao_regional,
        "idioma": video.idioma,
        "licenca": video.licenca,
        "categoria_id": video.categoria_id,
        "conteudo_sintetico": video.conteudo_sintetico,
    })
}

fn video_do_cache(valor: &Value) -> Option<VideoResumo> {
    let id = valor.get("id")?.as_str()?.to_string();
    let titulo = valor.get("titulo")?.as_str()?.to_string();
    let url = valor
        .get("url")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| VideoResumo::url_do_id(&id));
    Some(VideoResumo {
        id,
        titulo,
        canal: valor
            .get("canal")
            .and_then(Value::as_str)
            .map(str::to_string),
        canal_id: valor
            .get("canal_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        duracao_segundos: valor.get("duracao_segundos").and_then(Value::as_u64),
        visualizacoes: valor.get("visualizacoes").and_then(Value::as_u64),
        publicado_em: valor
            .get("publicado_em")
            .and_then(Value::as_str)
            .map(str::to_string),
        ao_vivo: valor
            .get("ao_vivo")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        url,
        miniatura: valor
            .get("miniatura")
            .and_then(Value::as_str)
            .map(str::to_string),
        descricao: valor
            .get("descricao")
            .and_then(Value::as_str)
            .map(str::to_string),
        curtidas: valor.get("curtidas").and_then(Value::as_u64),
        contagem_comentarios: valor.get("contagem_comentarios").and_then(Value::as_u64),
        legendas: valor
            .get("legendas")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        hd: valor.get("hd").and_then(Value::as_bool).unwrap_or(false),
        incorporavel: valor.get("incorporavel").and_then(Value::as_bool),
        espectadores_ao_vivo: valor.get("espectadores_ao_vivo").and_then(Value::as_u64),
        restricao_regional: valor
            .get("restricao_regional")
            .and_then(Value::as_str)
            .map(str::to_string),
        idioma: valor
            .get("idioma")
            .and_then(Value::as_str)
            .map(str::to_string),
        licenca: valor
            .get("licenca")
            .and_then(Value::as_str)
            .map(str::to_string),
        categoria_id: valor
            .get("categoria_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        conteudo_sintetico: valor.get("conteudo_sintetico").and_then(Value::as_bool),
    })
}

fn interpretar_cache_inscricoes(
    texto: &str,
    feeds: &[String],
    agora: u64,
) -> Option<Vec<VideoResumo>> {
    let valor: Value = serde_json::from_str(texto).ok()?;
    let atualizado_em = valor.get("atualizado_em")?.as_u64()?;
    if agora.saturating_sub(atualizado_em) > CACHE_INSCRICOES_SEGUNDOS {
        return None;
    }

    let cache_feeds: Vec<&str> = valor
        .get("feeds")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let feeds_atuais: Vec<&str> = feeds.iter().map(String::as_str).collect();
    if cache_feeds != feeds_atuais {
        return None;
    }

    Some(
        valor
            .get("videos")?
            .as_array()?
            .iter()
            .filter_map(video_do_cache)
            .collect(),
    )
}

/// Vídeos mais recentes de todos os canais inscritos, ordenados por data.
///
/// Os feeds RSS são baixados em lotes paralelos e o resultado fica em cache
/// por alguns minutos (`~/.cache/rusttube/inscricoes-videos.json`). O cache é
/// ignorado se as inscrições mudarem.
pub fn videos_de_inscricoes() -> Result<Vec<VideoResumo>, Erro> {
    let inscricoes = listar_inscricoes();
    if inscricoes.is_empty() {
        return Ok(Vec::new());
    }

    let mut feeds: Vec<String> = inscricoes.iter().map(|ins| ins.feed.clone()).collect();
    feeds.sort();
    let caminho = arquivo_cache(ARQUIVO_CACHE_INSCRICOES);
    let agora = unix_agora();

    if let Ok(texto) = fs::read_to_string(&caminho) {
        if let Some(videos) = interpretar_cache_inscricoes(&texto, &feeds, agora) {
            return Ok(videos);
        }
    }

    let mut videos = Vec::new();
    let mut falhas = 0usize;
    let mut primeiro_erro = None;

    for lote in inscricoes.chunks(FEEDS_PARALELOS) {
        let resultados = std::thread::scope(|escopo| {
            let handles: Vec<_> = lote
                .iter()
                .map(|ins| {
                    let feed = ins.feed.clone();
                    escopo.spawn(move || carregar_feed_rss(&feed))
                })
                .collect();
            handles
                .into_iter()
                .map(|handle| match handle.join() {
                    Ok(resultado) => resultado,
                    Err(_) => Err(Erro::ArgumentoInvalido(
                        "falha interna ao carregar feed RSS".to_string(),
                    )),
                })
                .collect::<Vec<_>>()
        });

        for (ins, resultado) in lote.iter().zip(resultados) {
            match resultado {
                Ok(mut itens) => {
                    for video in &mut itens {
                        if video.canal_id.is_none() {
                            video.canal_id = Some(ins.id.clone());
                        }
                        if video.canal.is_none() {
                            video.canal = Some(ins.nome.clone());
                        }
                    }
                    videos.append(&mut itens);
                }
                Err(erro) => {
                    falhas += 1;
                    if primeiro_erro.is_none() {
                        primeiro_erro = Some(erro);
                    }
                }
            }
        }
    }

    if videos.is_empty() && falhas == inscricoes.len() {
        return Err(primeiro_erro.unwrap_or_else(|| {
            Erro::ArgumentoInvalido("nenhum feed RSS pôde ser carregado".to_string())
        }));
    }

    let videos = ordenar_e_limitar_videos(videos);

    let cache = json!({
        "atualizado_em": agora,
        "feeds": feeds,
        "videos": videos.iter().map(video_para_cache).collect::<Vec<_>>(),
    });
    if let Ok(corpo) = serde_json::to_string_pretty(&cache) {
        let _ = gravar_atomico(&caminho, &corpo, "cache de inscrições");
    }

    Ok(videos)
}

fn carregar_feed_rss(url: &str) -> Result<Vec<VideoResumo>, Erro> {
    let url = normalizar_url_feed_rss(url)?;
    let corpo = crate::comando::capturar_limitado(
        "curl",
        &[
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "3",
            "--max-time",
            "15",
            "--max-filesize",
            "4194304",
            &url,
        ],
        crate::comando::LIMITE_SAIDA_REDE,
    )?;
    Ok(parse_atom(&corpo))
}

fn texto_xml(no: roxmltree::Node<'_, '_>, nome_local: &str) -> Option<String> {
    no.descendants()
        .find(|n| n.is_element() && n.tag_name().name() == nome_local)
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

fn parse_atom(xml: &str) -> Vec<VideoResumo> {
    const MAX_ENTRADAS: usize = 200;
    const MAX_TAMANHO: usize = 4 * 1024 * 1024;
    if xml.len() > MAX_TAMANHO {
        return Vec::new();
    }

    let doc = match roxmltree::Document::parse(xml) {
        Ok(doc) => doc,
        Err(_) => return Vec::new(),
    };

    let mut videos = Vec::new();
    for entry in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "entry")
    {
        if videos.len() >= MAX_ENTRADAS {
            break;
        }

        let id = texto_xml(entry, "videoId").unwrap_or_default();
        if id.is_empty() {
            continue;
        }

        let titulo = texto_xml(entry, "title").unwrap_or_else(|| "Sem título".to_string());
        let canal = entry
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "author")
            .and_then(|autor| texto_xml(autor, "name"))
            .or_else(|| texto_xml(entry, "name"));
        let canal_id = texto_xml(entry, "channelId");
        let publicado_em = texto_xml(entry, "published");
        let url = format!("https://www.youtube.com/watch?v={id}");
        let miniatura = Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"));

        videos.push(VideoResumo {
            id: id.clone(),
            titulo,
            canal,
            canal_id,
            duracao_segundos: None,
            visualizacoes: None,
            publicado_em,
            ao_vivo: false,
            url,
            miniatura,
            descricao: None,
            curtidas: None,
            contagem_comentarios: None,
            legendas: false,
            hd: false,
            incorporavel: None,
            espectadores_ao_vivo: None,
            restricao_regional: None,
            idioma: None,
            licenca: None,
            categoria_id: None,
            conteudo_sintetico: None,
        });
    }

    videos
}

fn carregar_lista(caminho: &Path) -> Vec<Value> {
    fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Default)]
pub struct Preferencias {
    pub volume: Option<f64>,
    pub sponsorblock: Option<bool>,
    pub regiao: Option<String>,
    pub idioma: Option<String>,
    pub autoplay: Option<bool>,
    /// Qualidade preferida (`auto`, `720`, `480`, `360`, `best`).
    pub qualidade: Option<String>,
    /// Velocidade de reprodução (0,25 a 3).
    pub velocidade: Option<f64>,
    /// Repetir o vídeo ao terminar.
    pub repetir: Option<bool>,
    /// Barra lateral recolhida (somente ícones).
    pub barra_lateral_recolhida: Option<bool>,
    /// Intervalo (segundos) dos botões/atalhos de avanço e retrocesso.
    pub pulo_segundos: Option<u32>,
    /// Filtros de busca.
    pub ordem_busca: Option<String>,
    pub duracao_busca: Option<String>,
    pub ao_vivo_busca: Option<bool>,
    pub definicao_busca: Option<String>,
    pub legenda_busca: Option<bool>,
    pub incorporavel_busca: Option<bool>,
    pub periodo_busca: Option<String>,
    /// Legendas/CC ativadas no player.
    pub legendas: Option<bool>,
    /// Código do idioma/faixa de legenda preferido (`None` = automático).
    pub legenda_idioma: Option<String>,
    /// Último modo de download escolhido (`video` ou `audio`).
    pub download_modo: Option<String>,
    /// Última qualidade de vídeo escolhida para download (`best`, `1080`...).
    pub download_qualidade: Option<String>,
    /// Última pasta de destino usada no download (vazio = padrão).
    pub download_destino: Option<String>,
}

/// Versão do formato de `preferencias.json` (migrações incrementais).
pub const VERSAO_PREFERENCIAS: u64 = 1;

pub fn carregar_preferencias() -> Preferencias {
    let caminho = arquivo("preferencias.json");
    let v = fs::read_to_string(caminho)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .unwrap_or(Value::Null);
    Preferencias {
        volume: v.get("volume").and_then(Value::as_f64),
        sponsorblock: v.get("sponsorblock").and_then(Value::as_bool),
        regiao: v.get("regiao").and_then(Value::as_str).map(str::to_string),
        idioma: v.get("idioma").and_then(Value::as_str).map(str::to_string),
        autoplay: v.get("autoplay").and_then(Value::as_bool),
        qualidade: v
            .get("qualidade")
            .and_then(Value::as_str)
            .map(str::to_string),
        velocidade: v.get("velocidade").and_then(Value::as_f64),
        repetir: v.get("repetir").and_then(Value::as_bool),
        barra_lateral_recolhida: v.get("barra_lateral_recolhida").and_then(Value::as_bool),
        pulo_segundos: v
            .get("pulo_segundos")
            .and_then(Value::as_u64)
            .map(|n| n as u32),
        ordem_busca: v
            .get("ordem_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        duracao_busca: v
            .get("duracao_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        ao_vivo_busca: v.get("ao_vivo_busca").and_then(Value::as_bool),
        definicao_busca: v
            .get("definicao_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        legenda_busca: v.get("legenda_busca").and_then(Value::as_bool),
        incorporavel_busca: v.get("incorporavel_busca").and_then(Value::as_bool),
        periodo_busca: v
            .get("periodo_busca")
            .and_then(Value::as_str)
            .map(str::to_string),
        legendas: v.get("legendas").and_then(Value::as_bool),
        legenda_idioma: v
            .get("legenda_idioma")
            .and_then(Value::as_str)
            .map(str::to_string),
        download_modo: v
            .get("download_modo")
            .and_then(Value::as_str)
            .map(str::to_string),
        download_qualidade: v
            .get("download_qualidade")
            .and_then(Value::as_str)
            .map(str::to_string),
        download_destino: v
            .get("download_destino")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

pub fn salvar_preferencias(prefs: &Preferencias) -> Result<(), Erro> {
    let caminho = arquivo("preferencias.json");
    let mut obj = serde_json::Map::new();
    obj.insert("versao".to_string(), json!(VERSAO_PREFERENCIAS));
    if let Some(v) = prefs.volume {
        obj.insert("volume".to_string(), json!(v));
    }
    if let Some(v) = prefs.sponsorblock {
        obj.insert("sponsorblock".to_string(), json!(v));
    }
    if let Some(v) = &prefs.regiao {
        obj.insert("regiao".to_string(), json!(v));
    }
    if let Some(v) = &prefs.idioma {
        obj.insert("idioma".to_string(), json!(v));
    }
    if let Some(v) = prefs.autoplay {
        obj.insert("autoplay".to_string(), json!(v));
    }
    if let Some(v) = &prefs.qualidade {
        obj.insert("qualidade".to_string(), json!(v));
    }
    if let Some(v) = prefs.velocidade {
        obj.insert("velocidade".to_string(), json!(v));
    }
    if let Some(v) = prefs.repetir {
        obj.insert("repetir".to_string(), json!(v));
    }
    if let Some(v) = prefs.barra_lateral_recolhida {
        obj.insert("barra_lateral_recolhida".to_string(), json!(v));
    }
    if let Some(v) = prefs.pulo_segundos {
        obj.insert("pulo_segundos".to_string(), json!(v));
    }
    if let Some(v) = &prefs.ordem_busca {
        obj.insert("ordem_busca".to_string(), json!(v));
    }
    if let Some(v) = &prefs.duracao_busca {
        obj.insert("duracao_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.ao_vivo_busca {
        obj.insert("ao_vivo_busca".to_string(), json!(v));
    }
    if let Some(v) = &prefs.definicao_busca {
        obj.insert("definicao_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.legenda_busca {
        obj.insert("legenda_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.incorporavel_busca {
        obj.insert("incorporavel_busca".to_string(), json!(v));
    }
    if let Some(v) = &prefs.periodo_busca {
        obj.insert("periodo_busca".to_string(), json!(v));
    }
    if let Some(v) = prefs.legendas {
        obj.insert("legendas".to_string(), json!(v));
    }
    if let Some(v) = &prefs.legenda_idioma {
        obj.insert("legenda_idioma".to_string(), json!(v));
    }
    if let Some(v) = &prefs.download_modo {
        obj.insert("download_modo".to_string(), json!(v));
    }
    if let Some(v) = &prefs.download_qualidade {
        obj.insert("download_qualidade".to_string(), json!(v));
    }
    if let Some(v) = &prefs.download_destino {
        obj.insert("download_destino".to_string(), json!(v));
    }
    let corpo =
        serde_json::to_string_pretty(&Value::Object(obj)).map_err(|e| Erro::RespostaInvalida {
            programa: "preferências".to_string(),
            motivo: e.to_string(),
        })?;
    gravar_atomico(&caminho, &corpo, "preferências")
}

fn salvar_lista(caminho: &Path, itens: &[Value]) -> Result<(), Erro> {
    let corpo = serde_json::to_string_pretty(&Value::Array(itens.to_vec())).map_err(|e| {
        Erro::RespostaInvalida {
            programa: "biblioteca".to_string(),
            motivo: e.to_string(),
        }
    })?;
    gravar_atomico(caminho, &corpo, "biblioteca")
}

fn salvar_lista_sem_lock(caminho: &Path, itens: &[Value]) -> Result<(), Erro> {
    let corpo = serde_json::to_string_pretty(&Value::Array(itens.to_vec())).map_err(|e| {
        Erro::RespostaInvalida {
            programa: "biblioteca".to_string(),
            motivo: e.to_string(),
        }
    })?;
    gravar_atomico_sem_lock(caminho, &corpo, "biblioteca")
}

fn modificar_lista<F>(caminho: &Path, f: F) -> Result<(), Erro>
where
    F: FnOnce(&mut Vec<Value>),
{
    let _mutacao = bloquear_mutacao();
    let _lock = bloqueio_arquivo(caminho);
    let _guard = _lock.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut itens = carregar_lista(caminho);
    f(&mut itens);
    salvar_lista_sem_lock(caminho, &itens)
}

fn gravar_atomico(caminho: &Path, corpo: &str, contexto: &str) -> Result<(), Erro> {
    let _lock = bloqueio_arquivo(caminho);
    let _guard = _lock.lock().unwrap_or_else(|poison| poison.into_inner());
    gravar_atomico_sem_lock(caminho, corpo, contexto)
}

fn gravar_atomico_sem_lock(caminho: &Path, corpo: &str, contexto: &str) -> Result<(), Erro> {
    if let Some(pai) = caminho.parent() {
        fs::create_dir_all(pai).map_err(|fonte| Erro::Ambiente {
            descricao: format!("criar diretório {}", pai.display()),
            fonte,
        })?;
    }

    let nome = caminho
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("arquivo.json");
    let contador = CONTADOR_TMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = caminho.with_file_name(format!(".{nome}.tmp-{}-{contador}", std::process::id()));

    let mut arquivo_tmp = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp)
        }
        #[cfg(not(unix))]
        {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)
        }
    }
    .map_err(|fonte| Erro::Ambiente {
        descricao: format!("salvar {contexto} ({})", tmp.display()),
        fonte,
    })?;

    let resultado = (|| {
        arquivo_tmp
            .write_all(corpo.as_bytes())
            .map_err(|fonte| Erro::Ambiente {
                descricao: format!("salvar {contexto} ({})", tmp.display()),
                fonte,
            })?;
        arquivo_tmp.flush().map_err(|fonte| Erro::Ambiente {
            descricao: format!("salvar {contexto} ({})", tmp.display()),
            fonte,
        })?;
        arquivo_tmp.sync_all().map_err(|fonte| Erro::Ambiente {
            descricao: format!("salvar {contexto} ({})", tmp.display()),
            fonte,
        })?;
        fs::rename(&tmp, caminho).map_err(|fonte| Erro::Ambiente {
            descricao: format!("salvar {contexto} ({})", caminho.display()),
            fonte,
        })?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(caminho, fs::Permissions::from_mode(0o600));
        }

        Ok(())
    })();

    if resultado.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    resultado
}

fn item_para_video(v: Value) -> Option<VideoResumo> {
    let id = v.get("id")?.as_str()?.to_string();
    let titulo = v.get("titulo")?.as_str()?.to_string();
    let url = v
        .get("url")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| VideoResumo::url_do_id(&id));
    Some(VideoResumo {
        id,
        titulo,
        canal: v.get("canal").and_then(Value::as_str).map(str::to_string),
        canal_id: v
            .get("canal_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        duracao_segundos: v
            .get("duracao")
            .and_then(Value::as_u64)
            .filter(|total| *total > 0),
        visualizacoes: v.get("visualizacoes").and_then(Value::as_u64),
        publicado_em: None,
        ao_vivo: false,
        url,
        miniatura: v
            .get("miniatura")
            .and_then(Value::as_str)
            .map(str::to_string),
        descricao: None,
        curtidas: None,
        contagem_comentarios: None,
        legendas: false,
        hd: false,
        incorporavel: None,
        espectadores_ao_vivo: None,
        restricao_regional: None,
        idioma: None,
        licenca: None,
        categoria_id: None,
        conteudo_sintetico: None,
    })
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Estado resumido do player, usado pelo comando `status` e pela interface.
#[derive(Debug, Clone, PartialEq)]
pub struct EstadoPlayer {
    pub ocioso: bool,
    pub fim: bool,
    pub titulo: Option<String>,
    pub posicao: Option<f64>,
    pub duracao: Option<f64>,
    pub pausado: bool,
    pub volume: Option<f64>,
    /// Proporção (largura/altura) do vídeo carregado, quando conhecida.
    pub aspecto: Option<f64>,
}

/// Eventos que o observador do mpv envia para a interface.
#[derive(Debug, Clone, PartialEq)]
pub enum EventoPlayer {
    /// Uma ou mais propriedades mudaram; o estado é um retrato do player.
    Estado(EstadoPlayer),
    /// O vídeo atual chegou ao fim.
    Fim,
    /// A reprodução falhou, com o motivo informado pelo mpv.
    Falha(String),
    /// O ponteiro do mouse se moveu sobre a janela do mpv (usado pelo
    /// auto-hide da barra de controles em tela cheia).
    AtividadeMouse,
}

impl Default for EstadoPlayer {
    fn default() -> Self {
        Self {
            ocioso: true,
            fim: false,
            titulo: None,
            posicao: None,
            duracao: None,
            pausado: false,
            volume: None,
            aspecto: None,
        }
    }
}

/// Consulta o estado atual do mpv.
pub fn estado() -> Result<EstadoPlayer, Erro> {
    let mut conexao = Conexao::conectar()?;

    Ok(EstadoPlayer {
        ocioso: conexao
            .consultar("idle-active")?
            .and_then(|valor| valor.as_bool())
            .unwrap_or(true),
        fim: conexao
            .consultar("eof-reached")?
            .and_then(|valor| valor.as_bool())
            .unwrap_or(false),
        titulo: conexao
            .consultar("media-title")?
            .and_then(|valor| valor.as_str().map(str::to_string)),
        posicao: conexao
            .consultar("time-pos")?
            .and_then(|valor| valor.as_f64()),
        duracao: conexao
            .consultar("duration")?
            .and_then(|valor| valor.as_f64()),
        pausado: conexao
            .consultar("pause")?
            .and_then(|valor| valor.as_bool())
            .unwrap_or(false),
        volume: conexao
            .consultar("volume")?
            .and_then(|valor| valor.as_f64()),
        aspecto: conexao
            .consultar("video-params/aspect")?
            .and_then(|valor| valor.as_f64()),
    })
}

/// Handle do observador do mpv; solicita parada ao ser descartado.
pub struct ObservadorPlayer {
    parar: Arc<AtomicBool>,
}

impl Drop for ObservadorPlayer {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

/// Inicia, em segundo plano, um observador dos eventos do mpv.
pub fn iniciar_observador<F>(callback: F) -> ObservadorPlayer
where
    F: Fn(EventoPlayer) + Send + 'static,
{
    let parar = Arc::new(AtomicBool::new(false));
    let parar_thread = Arc::clone(&parar);
    thread::spawn(move || {
        let mut estado = EstadoPlayer::default();

        while !parar_thread.load(Ordering::Relaxed) {
            let resultado = Conexao::conectar_observador().and_then(|mut conexao| {
                conexao.observar(&PROPRIEDADES_OBSERVADAS)?;
                conexao.acompanhar(&mut estado, &callback)
            });

            let _ = resultado;
            if parar_thread.load(Ordering::Relaxed) {
                break;
            }

            if estado != EstadoPlayer::default() {
                estado = EstadoPlayer::default();
                callback(EventoPlayer::Estado(estado.clone()));
            }

            let mut restante = INTERVALO_RECONEXAO;
            while restante > Duration::from_millis(0) {
                if parar_thread.load(Ordering::Relaxed) {
                    return;
                }
                let fatia = std::cmp::min(restante, Duration::from_millis(100));
                thread::sleep(fatia);
                restante = restante.saturating_sub(fatia);
            }
        }
    });

    ObservadorPlayer { parar }
}

/// Lê o final do log do mpv para dar uma causa mais útil ao usuário.
pub(crate) fn diagnosticar_falha_recente() -> Option<String> {
    let log = caminho_log();
    let conteudo = fs::read_to_string(log).ok()?;
    let cauda: Vec<&str> = conteudo.lines().rev().take(80).collect();

    let tem_bot = cauda.iter().any(|l| {
        l.contains("Sign in to confirm")
            || l.contains("confirm you’re not a bot")
            || l.contains("confirm you're not a bot")
    });
    if tem_bot {
        return Some(
            "YouTube pediu confirmação anti-bot. Atualize o yt-dlp e/ou configure cookies no config.json (ytdlp_raw_options).".to_string(),
        );
    }

    let tem_403 = cauda.iter().any(|l| {
        l.contains("HTTP Error 403")
            || l.contains("HTTP error 403")
            || l.contains("403: Forbidden")
            || l.contains("403 Forbidden")
    });
    if tem_403 {
        return Some(
            "acesso/stream negado pelo YouTube (HTTP 403). Pode ser link expirado ou bloqueio; tente abrir de novo e atualizar o yt-dlp.".to_string(),
        );
    }

    let tem_ytdl = cauda.iter().find_map(|l| {
        if l.contains("[ytdl_hook]") && l.contains("ERROR:") {
            Some(l.trim().to_string())
        } else {
            None
        }
    });
    if let Some(linha) = tem_ytdl {
        let curta: String = linha.chars().take(180).collect();
        return Some(curta);
    }

    if cauda.iter().any(|l| {
        l.contains("No video or audio streams selected")
            || l.contains("Failed to recognize file format")
    }) {
        return Some(
            "mpv não obteve stream válido (URL expirada, bloqueio do YouTube ou yt-dlp desatualizado).".to_string(),
        );
    }

    None
}

/// Atualiza o estado local com uma mensagem do mpv e devolve o evento
/// correspondente, quando houver algo para a interface.
pub(crate) fn interpretar_mensagem(
    mensagem: &Value,
    estado: &mut EstadoPlayer,
) -> Option<EventoPlayer> {
    match mensagem.get("event").and_then(Value::as_str)? {
        "property-change" => {
            let nome = mensagem
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if nome == "mouse-pos" {
                let sobre_video = mensagem
                    .get("data")
                    .and_then(|dado| dado.get("hover"))
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                return if sobre_video {
                    Some(EventoPlayer::AtividadeMouse)
                } else {
                    None
                };
            }
            atualizar_propriedade(estado, nome, mensagem.get("data"));
            Some(EventoPlayer::Estado(estado.clone()))
        }
        "file-loaded" => {
            estado.fim = false;
            estado.ocioso = false;
            Some(EventoPlayer::Estado(estado.clone()))
        }
        "idle" => {
            estado.ocioso = true;
            Some(EventoPlayer::Estado(estado.clone()))
        }
        "end-file" => match mensagem
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "eof" => {
                estado.fim = true;
                Some(EventoPlayer::Fim)
            }
            "error" => {
                let motivo = mensagem
                    .get("error")
                    .and_then(Value::as_str)
                    .or_else(|| mensagem.get("file_error").and_then(Value::as_str))
                    .unwrap_or("erro desconhecido no mpv");
                let detalhe = diagnosticar_falha_recente();
                let texto = match detalhe {
                    Some(d) if !d.is_empty() => format!("{motivo} — {d}"),
                    _ => motivo.to_string(),
                };
                Some(EventoPlayer::Falha(texto))
            }
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn atualizar_propriedade(estado: &mut EstadoPlayer, nome: &str, dado: Option<&Value>) {
    match nome {
        "time-pos" => estado.posicao = dado.and_then(Value::as_f64),
        "duration" => estado.duracao = dado.and_then(Value::as_f64),
        "pause" => {
            estado.pausado = dado.and_then(Value::as_bool).unwrap_or(false);
        }
        "volume" => estado.volume = dado.and_then(Value::as_f64),
        "video-params/aspect" => estado.aspecto = dado.and_then(Value::as_f64),
        "idle-active" => {
            estado.ocioso = dado.and_then(Value::as_bool).unwrap_or(true);
        }
        "eof-reached" => {
            estado.fim = dado.and_then(Value::as_bool).unwrap_or(false);
        }
        "media-title" => {
            estado.titulo = dado.and_then(Value::as_str).map(str::to_string);
        }
        _ => {}
    }
}

/// Tempo entre tentativas de reconectar o observador ao mpv.
pub(crate) const INTERVALO_RECONEXAO: Duration = Duration::from_secs(1);

/// Propriedades observadas no mpv e os identificadores usados nos eventos.
pub(crate) const PROPRIEDADES_OBSERVADAS: [(&str, u64); 9] = [
    ("time-pos", 1),
    ("duration", 2),
    ("pause", 3),
    ("volume", 4),
    ("idle-active", 5),
    ("eof-reached", 6),
    ("media-title", 7),
    ("video-params/aspect", 8),
    ("mouse-pos", 9),
];

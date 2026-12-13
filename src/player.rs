// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{comando, erro::Erro};

const NOME_SOCKET: &str = "rusttube-mpv.sock";

/// Formato preferido: H.264 até 720p (único codec com VA-API nesta GPU).
/// Inclui fallbacks para evitar ficar sem áudio quando um stream expira (403).
const FORMATO_YTDLP: &str =
    "bv*[height<=720][vcodec^=avc1]+ba/b[height<=720][vcodec^=avc1]/bv*[height<=720]+ba/b[height<=720]/best";

/// Qualidade configurada pelo usuário (`auto`, `720`, `480`, `360`, `1080`,
/// `best`). Valores desconhecidos caem em `auto`.
pub fn qualidade_atual() -> String {
    let valor = crate::biblioteca::carregar_preferencias()
        .qualidade
        .unwrap_or_else(|| "auto".to_string());
    normalizar_qualidade(&valor).to_string()
}

fn normalizar_qualidade(valor: &str) -> &'static str {
    match valor.trim() {
        "360" => "360",
        "480" => "480",
        "720" => "720",
        "1080" => "1080",
        "best" => "best",
        _ => "auto",
    }
}

fn formato_ytdlp(qualidade: &str) -> String {
    match qualidade {
        "360" => "bv*[height<=360][vcodec^=avc1]+ba/b[height<=360][vcodec^=avc1]/bv*[height<=360]+ba/b[height<=360]/best".to_string(),
        "480" => "bv*[height<=480][vcodec^=avc1]+ba/b[height<=480][vcodec^=avc1]/bv*[height<=480]+ba/b[height<=480]/best".to_string(),
        "1080" => "bv*[height<=1080][vcodec^=avc1]+ba/b[height<=1080][vcodec^=avc1]/bv*[height<=1080]+ba/b[height<=1080]/best".to_string(),
        "best" => "bv*+ba/b".to_string(),
        "720" => FORMATO_YTDLP.to_string(),
        _ => FORMATO_YTDLP.to_string(),
    }
}

const ESPERA_SOCKET: Duration = Duration::from_secs(5);
const INTERVALO_ESPERA: Duration = Duration::from_millis(100);
const TEMPO_LIMITE_IPC: Duration = Duration::from_secs(10);

/// Intervalo mínimo entre eventos de posição enviados à interface.
const INTERVALO_TEMPO: Duration = Duration::from_millis(250);

/// Tempo entre tentativas de reconectar o observador ao mpv.
const INTERVALO_RECONEXAO: Duration = Duration::from_secs(1);

/// Propriedades observadas no mpv e os identificadores usados nos eventos.
const PROPRIEDADES_OBSERVADAS: [(&str, u64); 7] = [
    ("time-pos", 1),
    ("duration", 2),
    ("pause", 3),
    ("volume", 4),
    ("idle-active", 5),
    ("eof-reached", 6),
    ("media-title", 7),
];

/// Devolve a primeira linha de `mpv --version`, que traz a versão do player.
pub fn versao() -> Result<String, Erro> {
    let saida = comando::capturar("mpv", &["--version"])?;
    Ok(saida
        .lines()
        .next()
        .unwrap_or("versão desconhecida")
        .trim()
        .to_string())
}

/// Caminho do socket IPC, compartilhado entre execuções do RustTube.
///
/// Prefere `XDG_RUNTIME_DIR`, que é privado do usuário. Sem ele, usa um
/// diretório em `/tmp` com o nome do usuário.
pub fn caminho_socket() -> PathBuf {
    if let Ok(diretorio) = std::env::var("XDG_RUNTIME_DIR") {
        if !diretorio.trim().is_empty() {
            return PathBuf::from(diretorio).join(NOME_SOCKET);
        }
    }

    std::env::temp_dir()
        .join(format!("rusttube-{}", identificador_usuario()))
        .join("mpv.sock")
}

/// Caminho do log do mpv, útil quando a reprodução falha.
pub fn caminho_log() -> PathBuf {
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

    base.join("rusttube").join("mpv.log")
}

fn identificador_usuario() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "usuario".to_string())
        .chars()
        .filter(|caractere| {
            caractere.is_ascii_alphanumeric() || *caractere == '-' || *caractere == '_'
        })
        .collect()
}

fn preparar_diretorio(caminho: &Path) -> Result<(), Erro> {
    let Some(diretorio) = caminho.parent() else {
        return Ok(());
    };

    if diretorio.exists() {
        return Ok(());
    }

    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(diretorio)
        .map_err(|fonte| Erro::Ambiente {
            descricao: format!("o diretório {}", diretorio.display()),
            fonte,
        })
}

/// Garante que o mpv esteja rodando com o socket IPC do RustTube.
///
/// Se já houver uma instância respondendo no socket, nada é feito. Caso
/// contrário, inicia o mpv em segundo plano, sem terminal e com a saída em
/// `caminho_log`.
pub fn garantir_mpv() -> Result<(), Erro> {
    garantir_mpv_com_wid(None)
}

/// Garante o mpv para reprodução embutida em uma janela X11 (wid).
///
/// Se já existir um mpv rodando com outra janela/qualidade, ele é reiniciado
/// para usar a configuração atual (um mpv já aberto não pode ser
/// "reembutido" nem trocar o formato sem reiniciar).
pub fn garantir_mpv_embutido(wid: u64) -> Result<(), Erro> {
    garantir_mpv_com_wid(Some(wid))
}

/// Encerra processo mpv órfão do RustTube (preferindo o PID salvo).
fn encerrar_mpv_orfaos() {
    let mut matou = false;

    if let Some(pid) = pid_salvo() {
        if processo_e_mpv_do_rusttube(pid) {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            matou = true;
        }
    }

    // Fallback limitado: só procura processos mpv que referenciem nosso socket.
    if !matou {
        let padrao = caminho_socket().to_string_lossy().to_string();
        let _ = Command::new("pkill")
            .args(["-f", &padrao])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    let limite = Instant::now() + Duration::from_secs(1);
    while Instant::now() < limite {
        if !mpv_ativo() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }

    let _ = fs::remove_file(caminho_socket());
    let _ = fs::remove_file(caminho_wid());
    let _ = fs::remove_file(caminho_pid());
    let _ = fs::remove_file(caminho_qualidade());
}

fn processo_e_mpv_do_rusttube(pid: u32) -> bool {
    let cmdline = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let texto = String::from_utf8_lossy(&cmdline);
    texto.contains("mpv") && texto.contains("rusttube-mpv.sock")
}

pub fn mpv_ativo() -> bool {
    UnixStream::connect(caminho_socket()).is_ok()
}

fn caminho_wid() -> PathBuf {
    caminho_socket().with_extension("wid")
}

fn caminho_pid() -> PathBuf {
    caminho_socket().with_extension("pid")
}

fn caminho_qualidade() -> PathBuf {
    caminho_socket().with_extension("qualidade")
}

fn qualidade_salva() -> Option<String> {
    fs::read_to_string(caminho_qualidade())
        .ok()
        .map(|texto| texto.trim().to_string())
        .filter(|texto| !texto.is_empty())
}

fn salvar_qualidade(qualidade: &str) {
    let caminho = caminho_qualidade();
    let _ = preparar_diretorio(&caminho);
    let _ = fs::write(caminho, qualidade);
}

fn wid_salvo() -> Option<u64> {
    fs::read_to_string(caminho_wid())
        .ok()
        .and_then(|t| t.trim().parse().ok())
}

fn salvar_wid(wid: Option<u64>) {
    let caminho = caminho_wid();
    match wid {
        Some(valor) => {
            let _ = preparar_diretorio(&caminho);
            let _ = fs::write(caminho, valor.to_string());
        }
        None => {
            let _ = fs::remove_file(caminho);
        }
    }
}

fn salvar_pid(pid: u32) {
    let caminho = caminho_pid();
    let _ = preparar_diretorio(&caminho);
    let _ = fs::write(caminho, pid.to_string());
}

fn pid_salvo() -> Option<u32> {
    fs::read_to_string(caminho_pid())
        .ok()
        .and_then(|t| t.trim().parse().ok())
}

fn garantir_mpv_com_wid(wid: Option<u64>) -> Result<(), Erro> {
    let socket = caminho_socket();
    let qualidade = qualidade_atual();

    if UnixStream::connect(&socket).is_ok() {
        let qualidade_ok = qualidade_salva().unwrap_or_else(|| "auto".to_string()) == qualidade;
        let wid_ok = wid_salvo() == wid;
        if qualidade_ok && wid_ok {
            return Ok(());
        }

        // O mpv em execução usa outra janela/qualidade. Como essas opções só
        // valem na inicialização, encerra e recria com a configuração atual.
        let _ = sair();
        let limite = Instant::now() + Duration::from_secs(2);
        while Instant::now() < limite {
            if !mpv_ativo() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        encerrar_mpv_orfaos();
    } else {
        // Socket órfão de uma instância que morreu: limpa antes de recriar.
        let _ = fs::remove_file(&socket);
        if pid_salvo().is_some() {
            encerrar_mpv_orfaos();
        }
    }

    preparar_diretorio(&socket)?;

    let log = caminho_log();
    preparar_diretorio(&log)?;

    // Evita crescimento indefinido do log entre sessões.
    if fs::metadata(&log)
        .map(|metadados| metadados.len() > 1_000_000)
        .unwrap_or(false)
    {
        let _ = fs::write(&log, b"");
    }

    let arquivo = OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(&log)
        .map_err(|fonte| Erro::Ambiente {
            descricao: format!("o log {}", log.display()),
            fonte,
        })?;

    let saida = arquivo.try_clone().map_err(|fonte| Erro::Ambiente {
        descricao: format!("o log {}", log.display()),
        fonte,
    })?;

    let mut comando_mpv = Command::new("mpv");
    comando_mpv
        .arg("--no-config")
        .arg("--idle=yes")
        .arg(format!("--input-ipc-server={}", socket.display()))
        .arg("--hwdec=vaapi")
        .arg("--vo=gpu")
        .arg(format!("--ytdl-format={}", formato_ytdlp(&qualidade)));

    if let Some(opcoes) = crate::configuracao::ytdlp_raw_options() {
        comando_mpv.arg(format!("--ytdl-raw-options={opcoes}"));
    }

    comando_mpv
        .arg("--cache=yes")
        .arg("--cache-on-disk=no")
        .arg("--demuxer-readahead-secs=30")
        .arg("--keep-open=no")
        // Os controles ficam na barra do RustTube; sem OSC duplicado no mpv.
        .arg("--osc=no")
        .arg(format!("--speed={}", velocidade_atual()));

    if repetir_atual() {
        comando_mpv.arg("--loop-file=inf");
    }

    if let Some(wid) = wid {
        comando_mpv
            .arg(format!("--wid={wid}"))
            .arg("--force-window=no")
            .arg("--no-border")
            .arg("--x11-bypass-compositor=no");
    } else {
        comando_mpv
            .arg("--force-window=yes")
            .arg("--geometry=960x540");
    }

    let filho = comando_mpv
        .stdin(Stdio::null())
        .stdout(Stdio::from(saida))
        .stderr(Stdio::from(arquivo))
        .process_group(0)
        .spawn()
        .map_err(|fonte| {
            if fonte.kind() == io::ErrorKind::NotFound {
                Erro::ProgramaNaoEncontrado {
                    programa: "mpv".to_string(),
                    fonte,
                }
            } else {
                Erro::FalhaAoExecutar {
                    programa: "mpv".to_string(),
                    fonte,
                }
            }
        })?;
    salvar_pid(filho.id());

    let limite = Instant::now() + ESPERA_SOCKET;
    while Instant::now() < limite {
        if UnixStream::connect(&socket).is_ok() {
            salvar_wid(wid);
            salvar_qualidade(&qualidade);
            return Ok(());
        }
        std::thread::sleep(INTERVALO_ESPERA);
    }

    Err(Erro::PlayerIndisponivel {
        motivo: format!(
            "o socket não apareceu em {} s; veja o log em {}",
            ESPERA_SOCKET.as_secs(),
            log.display()
        ),
    })
}

/// Carrega uma URL no mpv, iniciando o player se necessário.
pub fn tocar(url: &str) -> Result<(), Erro> {
    validar_url(url)?;
    garantir_mpv()?;

    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("loadfile"), json!(url), json!("replace")])?;
    Ok(())
}

/// Carrega uma URL no mpv embutido em um XID da janela.
pub fn tocar_embutido(url: &str, wid: u64) -> Result<(), Erro> {
    validar_url(url)?;
    garantir_mpv_embutido(wid)?;

    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("loadfile"), json!(url), json!("replace")])?;
    Ok(())
}

/// Define o estado de pausa. `true` pausa; `false` continua.
pub fn definir_pausa(pausado: bool) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("set_property"), json!("pause"), json!(pausado)])?;
    Ok(())
}

/// Alterna entre pausado e tocando, devolvendo o novo estado.
pub fn alternar_pausa() -> Result<bool, Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("cycle"), json!("pause")])?;
    let pausado = conexao
        .consultar("pause")?
        .and_then(|valor| valor.as_bool())
        .unwrap_or(false);
    Ok(pausado)
}

/// Ajusta o volume (0 a 100).
pub fn definir_volume(volume: u32) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("set_property"), json!("volume"), json!(volume)])?;
    Ok(())
}

/// Velocidade de reprodução configurada (0,25x a 3x).
pub fn velocidade_atual() -> f64 {
    crate::biblioteca::carregar_preferencias()
        .velocidade
        .unwrap_or(1.0)
        .clamp(0.25, 3.0)
}

/// Indica se o vídeo atual deve repetir ao terminar.
pub fn repetir_atual() -> bool {
    crate::biblioteca::carregar_preferencias()
        .repetir
        .unwrap_or(false)
}

/// Ajusta a velocidade de reprodução em tempo real.
pub fn definir_velocidade(velocidade: f64) -> Result<(), Erro> {
    if !velocidade.is_finite() || !(0.25..=3.0).contains(&velocidade) {
        return Err(Erro::ArgumentoInvalido(format!(
            "velocidade fora da faixa: {velocidade} (use 0,25x a 3x)"
        )));
    }

    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("set_property"), json!("speed"), json!(velocidade)])?;
    Ok(())
}

/// Liga/desliga a repetição do vídeo atual.
pub fn definir_repeticao(ativa: bool) -> Result<(), Erro> {
    let valor = if ativa { json!("inf") } else { json!("no") };
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("set_property"), json!("loop-file"), valor])?;
    Ok(())
}

/// Lê o volume atual do mpv.
pub fn consultar_volume() -> Result<f64, Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao
        .consultar("volume")?
        .and_then(|valor| valor.as_f64())
        .ok_or_else(|| Erro::PlayerIndisponivel {
            motivo: "o mpv não devolveu o volume".to_string(),
        })
}

/// Move a reprodução em `segundos` para frente ou para trás.
pub fn mover(segundos: f64) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("seek"), json!(segundos), json!("relative")])?;
    Ok(())
}

/// Pula para uma posição absoluta, em segundos.
pub fn ir_para(segundos: f64) -> Result<(), Erro> {
    if !segundos.is_finite() {
        return Err(Erro::ArgumentoInvalido(
            "posição inválida para o seek".to_string(),
        ));
    }

    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("seek"), json!(segundos.max(0.0)), json!("absolute")])?;
    Ok(())
}

/// Para o vídeo atual e deixa o mpv ocioso.
pub fn parar() -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("stop")])?;
    Ok(())
}

/// Encerra o processo do mpv.
///
/// O comando é enviado sem `request_id` porque o mpv fecha a conexão ao sair
/// e não chega a responder.
pub fn sair() -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.enviar(&[json!("quit")])?;

    // O mpv costuma deixar o arquivo do socket para trás.
    let _ = fs::remove_file(caminho_socket());
    let _ = fs::remove_file(caminho_wid());
    let _ = fs::remove_file(caminho_pid());
    let _ = fs::remove_file(caminho_qualidade());
    Ok(())
}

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
        }
    }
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
    })
}

/// Inicia, em segundo plano, um observador dos eventos do mpv.
///
/// A thread tenta se conectar ao socket IPC a cada segundo, então pode ser
/// iniciada antes do mpv existir. Ao perder a conexão (fim do mpv), o estado
/// volta ao inicial e a reconexão continua até o processo terminar.
pub fn iniciar_observador<F>(callback: F)
where
    F: Fn(EventoPlayer) + Send + 'static,
{
    thread::spawn(move || {
        let mut estado = EstadoPlayer::default();

        loop {
            let resultado = Conexao::conectar_observador().and_then(|mut conexao| {
                conexao.observar(&PROPRIEDADES_OBSERVADAS)?;
                conexao.acompanhar(&mut estado, &callback)
            });

            // Conexão perdida (mpv encerrado ou ainda ausente): zera o estado
            // visível e tenta de novo depois de um intervalo.
            let _ = resultado;

            if estado != EstadoPlayer::default() {
                estado = EstadoPlayer::default();
                callback(EventoPlayer::Estado(estado.clone()));
            }

            thread::sleep(INTERVALO_RECONEXAO);
        }
    });
}

/// Lê o final do log do mpv para dar uma causa mais útil ao usuário.
fn diagnosticar_falha_recente() -> Option<String> {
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
fn interpretar_mensagem(mensagem: &Value, estado: &mut EstadoPlayer) -> Option<EventoPlayer> {
    match mensagem.get("event").and_then(Value::as_str)? {
        "property-change" => {
            let nome = mensagem
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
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

fn atualizar_propriedade(estado: &mut EstadoPlayer, nome: &str, dado: Option<&Value>) {
    match nome {
        "time-pos" => estado.posicao = dado.and_then(Value::as_f64),
        "duration" => estado.duracao = dado.and_then(Value::as_f64),
        "pause" => {
            estado.pausado = dado.and_then(Value::as_bool).unwrap_or(false);
        }
        "volume" => estado.volume = dado.and_then(Value::as_f64),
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

fn validar_url(url: &str) -> Result<(), Erro> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(())
    } else {
        Err(Erro::ArgumentoInvalido(format!(
            "URL inválida: {url} (use http:// ou https://)"
        )))
    }
}

/// Conexão de curta duração com o socket IPC do mpv.
struct Conexao {
    escrita: UnixStream,
    leitura: BufReader<UnixStream>,
    proximo_id: u64,
}

impl Conexao {
    fn conectar() -> Result<Self, Erro> {
        Self::conectar_com_limite(Some(TEMPO_LIMITE_IPC))
    }

    /// Conexão do observador: sem tempo limite de leitura, porque o mpv pode
    /// ficar longos períodos sem emitir eventos enquanto um vídeo toca.
    fn conectar_observador() -> Result<Self, Erro> {
        Self::conectar_com_limite(None)
    }

    fn conectar_com_limite(limite: Option<Duration>) -> Result<Self, Erro> {
        let fluxo =
            UnixStream::connect(caminho_socket()).map_err(|fonte| Erro::PlayerIndisponivel {
                motivo: format!(
                    "não foi possível conectar ao mpv ({fonte}); inicie com `rusttube tocar <url>`"
                ),
            })?;

        fluxo
            .set_read_timeout(limite)
            .map_err(|fonte| Erro::PlayerIndisponivel {
                motivo: format!("não foi possível configurar o socket IPC: {fonte}"),
            })?;

        let leitura =
            BufReader::new(
                fluxo
                    .try_clone()
                    .map_err(|fonte| Erro::PlayerIndisponivel {
                        motivo: format!("não foi possível duplicar o socket IPC: {fonte}"),
                    })?,
            );

        Ok(Self {
            escrita: fluxo,
            leitura,
            proximo_id: 0,
        })
    }

    /// Envia um comando e espera a resposta com o mesmo `request_id`.
    ///
    /// Eventos e respostas de outros comandos são descartados.
    fn comando(&mut self, partes: &[Value]) -> Result<Value, Erro> {
        self.proximo_id += 1;
        let id = self.proximo_id;

        self.enviar_com_id(partes, Some(id))?;

        loop {
            let Some(resposta) = self.ler_mensagem()? else {
                return Err(Erro::PlayerIndisponivel {
                    motivo: "o mpv encerrou a conexão".to_string(),
                });
            };

            if resposta.get("request_id").and_then(Value::as_u64) != Some(id) {
                continue;
            }

            if resposta.get("error").and_then(Value::as_str) == Some("success") {
                return Ok(resposta.get("data").cloned().unwrap_or(Value::Null));
            }

            let motivo = resposta
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("erro desconhecido")
                .to_string();

            return Err(Erro::ComandoRejeitado {
                comando: descrever(partes),
                motivo,
            });
        }
    }

    /// Envia um comando sem esperar resposta (usado por `quit`).
    fn enviar(&mut self, partes: &[Value]) -> Result<(), Erro> {
        self.enviar_com_id(partes, None)
    }

    fn enviar_com_id(&mut self, partes: &[Value], id: Option<u64>) -> Result<(), Erro> {
        let mut mensagem = json!({ "command": partes });
        if let Some(id) = id {
            mensagem["request_id"] = json!(id);
        }

        writeln!(self.escrita, "{mensagem}").map_err(|fonte| Erro::PlayerIndisponivel {
            motivo: format!("falha ao enviar comando ao mpv: {fonte}"),
        })?;

        self.escrita
            .flush()
            .map_err(|fonte| Erro::PlayerIndisponivel {
                motivo: format!("falha ao enviar comando ao mpv: {fonte}"),
            })
    }

    fn ler_mensagem(&mut self) -> Result<Option<Value>, Erro> {
        loop {
            let mut linha = String::new();
            let lidos =
                self.leitura
                    .read_line(&mut linha)
                    .map_err(|fonte| Erro::PlayerIndisponivel {
                        motivo: format!("falha ao ler do mpv: {fonte}"),
                    })?;

            if lidos == 0 {
                return Ok(None);
            }

            match serde_json::from_str(&linha) {
                Ok(mensagem) => return Ok(Some(mensagem)),
                Err(_) => continue,
            }
        }
    }

    /// Assina as propriedades informadas; o mpv passa a emitir
    /// `property-change` sempre que alguma delas muda.
    fn observar(&mut self, propriedades: &[(&str, u64)]) -> Result<(), Erro> {
        for (nome, id) in propriedades {
            self.enviar_com_id(&[json!("observe_property"), json!(*id), json!(*nome)], None)?;
        }

        Ok(())
    }

    /// Lê eventos do mpv até a conexão fechar, repassando-os ao chamador.
    ///
    /// Mudanças de posição são limitadas a uma por `INTERVALO_TEMPO` para não
    /// inundar a interface; as demais propriedades são enviadas na hora.
    fn acompanhar<F>(&mut self, estado: &mut EstadoPlayer, callback: &F) -> Result<(), Erro>
    where
        F: Fn(EventoPlayer),
    {
        let mut ultimo_envio = Instant::now();

        loop {
            let Some(mensagem) = self.ler_mensagem()? else {
                return Ok(());
            };

            let Some(evento) = interpretar_mensagem(&mensagem, estado) else {
                continue;
            };

            let somente_tempo = mensagem.get("event").and_then(Value::as_str)
                == Some("property-change")
                && mensagem.get("name").and_then(Value::as_str) == Some("time-pos");

            if somente_tempo && ultimo_envio.elapsed() < INTERVALO_TEMPO {
                continue;
            }

            ultimo_envio = Instant::now();
            callback(evento);
        }
    }

    /// Consulta uma propriedade; `None` quando o mpv não a tem no momento
    /// (por exemplo, `time-pos` com o player ocioso).
    fn consultar(&mut self, propriedade: &str) -> Result<Option<Value>, Erro> {
        match self.comando(&[json!("get_property"), json!(propriedade)]) {
            Ok(valor) => Ok(Some(valor)),
            Err(Erro::ComandoRejeitado { .. }) => Ok(None),
            Err(erro) => Err(erro),
        }
    }
}

fn descrever(partes: &[Value]) -> String {
    partes
        .iter()
        .map(|parte| {
            parte
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| parte.to_string())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod testes {
    use super::*;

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
}

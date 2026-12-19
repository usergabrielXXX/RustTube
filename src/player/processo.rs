// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;
use std::sync::{Mutex, OnceLock};

pub(crate) const NOME_SOCKET: &str = "rusttube-mpv.sock";

static LOCK_MPV: OnceLock<Mutex<()>> = OnceLock::new();

fn bloquear_inicio_mpv() -> std::sync::MutexGuard<'static, ()> {
    LOCK_MPV
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

#[cfg(unix)]
fn bloquear_inicio_mpv_arquivo() -> Option<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::AsRawFd;
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    const LOCK_EX: i32 = 2;

    let caminho = caminho_socket().with_extension("lock");
    let _ = preparar_diretorio(&caminho);
    let arquivo = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .open(&caminho)
        .ok()?;
    let rc = unsafe { flock(arquivo.as_raw_fd(), LOCK_EX) };
    if rc == 0 {
        Some(arquivo)
    } else {
        None
    }
}

#[cfg(not(unix))]
fn bloquear_inicio_mpv_arquivo() -> Option<std::fs::File> {
    None
}

/// Formato preferido: H.264 até 720p (único codec com VA-API nesta GPU).
/// Inclui fallbacks para evitar ficar sem áudio quando um stream expira (403).
pub(crate) const FORMATO_YTDLP: &str =
    "bv*[height<=720][vcodec^=avc1]+ba/b[height<=720][vcodec^=avc1]/bv*[height<=720]+ba/b[height<=720]/best";

/// Qualidade configurada pelo usuário (`auto`, `720`, `480`, `360`, `1080`,
/// `1440`, `2160`, `best`). Valores desconhecidos caem em `auto`.
pub fn qualidade_atual() -> String {
    let valor = crate::biblioteca::carregar_preferencias()
        .qualidade
        .unwrap_or_else(|| "auto".to_string());
    normalizar_qualidade(&valor).to_string()
}

pub(crate) fn normalizar_qualidade(valor: &str) -> &'static str {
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

pub(crate) fn formato_ytdlp(qualidade: &str) -> String {
    match qualidade {
        "360" => "bv*[height<=360][vcodec^=avc1]+ba/b[height<=360][vcodec^=avc1]/bv*[height<=360]+ba/b[height<=360]/best".to_string(),
        "480" => "bv*[height<=480][vcodec^=avc1]+ba/b[height<=480][vcodec^=avc1]/bv*[height<=480]+ba/b[height<=480]/best".to_string(),
        "1080" => "bv*[height<=1080][vcodec^=avc1]+ba/b[height<=1080][vcodec^=avc1]/bv*[height<=1080]+ba/b[height<=1080]/best".to_string(),
        "1440" => "bv*[height<=1440]+ba/b[height<=1440]/best".to_string(),
        "2160" => "bv*[height<=2160]+ba/b[height<=2160]/best".to_string(),
        "best" => "bv*+ba/b".to_string(),
        "720" => FORMATO_YTDLP.to_string(),
        _ => FORMATO_YTDLP.to_string(),
    }
}

pub(crate) const ESPERA_SOCKET: Duration = Duration::from_secs(5);

pub(crate) const INTERVALO_ESPERA: Duration = Duration::from_millis(100);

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

pub(crate) fn identificador_usuario() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_else(|_| "usuario".to_string())
        .chars()
        .filter(|caractere| {
            caractere.is_ascii_alphanumeric() || *caractere == '-' || *caractere == '_'
        })
        .collect()
}

pub(crate) fn preparar_diretorio(caminho: &Path) -> Result<(), Erro> {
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
pub(crate) fn encerrar_mpv_orfaos() {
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

pub(crate) fn processo_e_mpv_do_rusttube(pid: u32) -> bool {
    let cmdline = fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
    let texto = String::from_utf8_lossy(&cmdline);
    texto.contains("mpv") && texto.contains("rusttube-mpv.sock")
}

pub fn mpv_ativo() -> bool {
    UnixStream::connect(caminho_socket()).is_ok()
}

pub(crate) fn caminho_wid() -> PathBuf {
    caminho_socket().with_extension("wid")
}

pub(crate) fn caminho_pid() -> PathBuf {
    caminho_socket().with_extension("pid")
}

pub(crate) fn caminho_qualidade() -> PathBuf {
    caminho_socket().with_extension("qualidade")
}

pub(crate) fn caminho_input_conf() -> PathBuf {
    caminho_socket().with_extension("input.conf")
}

pub(crate) fn qualidade_salva() -> Option<String> {
    fs::read_to_string(caminho_qualidade())
        .ok()
        .map(|texto| texto.trim().to_string())
        .filter(|texto| !texto.is_empty())
}

pub(crate) fn salvar_qualidade(qualidade: &str) {
    let caminho = caminho_qualidade();
    let _ = preparar_diretorio(&caminho);
    let _ = fs::write(caminho, qualidade);
}

pub(crate) fn wid_salvo() -> Option<u64> {
    fs::read_to_string(caminho_wid())
        .ok()
        .and_then(|t| t.trim().parse().ok())
}

pub(crate) fn salvar_wid(wid: Option<u64>) {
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

pub(crate) fn salvar_pid(pid: u32) {
    let caminho = caminho_pid();
    let _ = preparar_diretorio(&caminho);
    let _ = fs::write(caminho, pid.to_string());
}

pub(crate) fn pid_salvo() -> Option<u32> {
    fs::read_to_string(caminho_pid())
        .ok()
        .and_then(|t| t.trim().parse().ok())
}

pub(crate) fn garantir_mpv_com_wid(wid: Option<u64>) -> Result<(), Erro> {
    let _lock = bloquear_inicio_mpv();
    let _lock_arquivo = bloquear_inicio_mpv_arquivo();

    let socket = caminho_socket();
    let qualidade = qualidade_atual();

    if UnixStream::connect(&socket).is_ok() {
        let qualidade_ok = qualidade_salva().unwrap_or_else(|| "auto".to_string()) == qualidade;
        let wid_ok = wid_salvo() == wid;
        let input_ok = caminho_socket().with_extension("input.v2").exists();
        if qualidade_ok && wid_ok && input_ok {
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

    let input_conf = caminho_input_conf();
    let _ = preparar_diretorio(&input_conf);
    let _ = fs::write(
        &input_conf,
        b"WHEEL_UP ignore
WHEEL_DOWN ignore
WHEEL_LEFT ignore
WHEEL_RIGHT ignore
",
    );

    let mut comando_mpv = Command::new("mpv");
    comando_mpv
        .arg("--no-config")
        .arg("--idle=yes")
        .arg(format!("--input-ipc-server={}", socket.display()))
        .arg(format!("--input-conf={}", input_conf.display()))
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
        .arg(format!("--speed={}", velocidade_atual()))
        .arg(format!("--volume={}", volume_inicial()));

    if repetir_atual() {
        comando_mpv.arg("--loop-file=inf");
    }

    if let Some(wid) = wid {
        comando_mpv
            .arg(format!("--wid={wid}"))
            // Em sessões Wayland com XWayland o `gpu-context=auto` pode
            // escolher o VO Wayland e ignorar o `--wid` X11; força X11/EGL e
            // não deixa o filho herdar WAYLAND_DISPLAY.
            .arg("--gpu-context=x11egl")
            .env_remove("WAYLAND_DISPLAY")
            .arg("--force-window=no")
            .arg("--no-border")
            .arg("--x11-bypass-compositor=no")
            // Os atalhos são tratados pela interface QML; o mpv não deve
            // capturar teclas nem roubar o foco do teclado.
            .arg("--input-default-bindings=no")
            .arg("--input-vo-keyboard=no")
            .arg("--focus-on-open=no")
            // O ponteiro é controlado pelo auto-hide da interface (tela cheia).
            .arg("--cursor-autohide=no");
    } else {
        comando_mpv
            .arg("--force-window=yes")
            .arg("--geometry=960x540");
    }

    let mut filho = comando_mpv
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
            let _ = fs::write(caminho_socket().with_extension("input.v2"), b"1");
            return Ok(());
        }

        match filho.try_wait() {
            Ok(Some(status)) => {
                let _ = fs::remove_file(caminho_pid());
                return Err(Erro::PlayerIndisponivel {
                    motivo: format!(
                        "o mpv encerrou antes de abrir o socket (status: {status}); veja o log em {}",
                        log.display()
                    ),
                });
            }
            Ok(None) => {}
            Err(_) => {}
        }

        std::thread::sleep(INTERVALO_ESPERA);
    }

    // O processo foi iniciado por este RustTube, mas não ficou pronto: encerra
    // e recolhe para não deixar mpv órfão disputando o socket.
    match filho.try_wait() {
        Ok(Some(_)) => {}
        _ => {
            let _ = filho.kill();
            let _ = filho.wait();
        }
    }
    let _ = fs::remove_file(caminho_pid());
    let _ = fs::remove_file(caminho_socket());

    Err(Erro::PlayerIndisponivel {
        motivo: format!(
            "o socket não apareceu em {} s; veja o log em {}",
            ESPERA_SOCKET.as_secs(),
            log.display()
        ),
    })
}

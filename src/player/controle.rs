// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

pub(crate) const TEMPO_LIMITE_IPC: Duration = Duration::from_secs(10);

/// Intervalo mínimo entre eventos de posição enviados à interface.
pub(crate) const INTERVALO_TEMPO: Duration = Duration::from_millis(250);

/// Intervalo mínimo entre eventos de movimento do mouse sobre o mpv.
pub(crate) const INTERVALO_MOUSE: Duration = Duration::from_millis(100);

/// Monta o comando `loadfile`, opcionalmente com posição inicial (segundos).
pub(crate) fn comando_loadfile(url: &str, inicio: Option<f64>) -> Vec<Value> {
    match inicio.filter(|segundos| segundos.is_finite() && *segundos > 0.0) {
        Some(segundos) => vec![
            json!("loadfile"),
            json!(url),
            json!("replace"),
            json!(format!("start={segundos:.3}")),
        ],
        None => vec![json!("loadfile"), json!(url), json!("replace")],
    }
}

/// Carrega uma URL no mpv, iniciando o player se necessário.
pub fn tocar(url: &str) -> Result<(), Erro> {
    tocar_com_inicio(url, None)
}

/// Carrega uma URL no mpv começando na posição informada (segundos).
pub fn tocar_com_inicio(url: &str, inicio: Option<f64>) -> Result<(), Erro> {
    validar_url(url)?;
    garantir_mpv()?;

    let mut conexao = Conexao::conectar()?;
    conexao.comando(&comando_loadfile(url, inicio))?;
    Ok(())
}

/// Carrega uma URL no mpv embutido começando na posição informada.
pub fn tocar_embutido_com_inicio(url: &str, wid: u64, inicio: Option<f64>) -> Result<(), Erro> {
    validar_url(url)?;
    garantir_mpv_embutido(wid)?;

    let mut conexao = Conexao::conectar()?;
    conexao.comando(&comando_loadfile(url, inicio))?;
    Ok(())
}

/// Define o estado de pausa. `true` pausa; `false` continua.
pub fn definir_pausa(pausado: bool) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("set_property"), json!("pause"), json!(pausado)])?;
    Ok(())
}

/// Comando IPC para ligar/desligar o preenchimento da janela (`panscan`).
///
/// Com `1.0` o mpv amplia o vídeo até cobrir toda a área (cortando o excesso
/// nas bordas); com `0.0` mantém a proporção original com barras.
pub(crate) fn comando_panscan(ativo: bool) -> Vec<Value> {
    vec![
        json!("set_property"),
        json!("panscan"),
        json!(if ativo { 1.0 } else { 0.0 }),
    ]
}

/// Liga/desliga o panscan (preenchimento da área do player sem barras).
pub fn definir_panscan(ativo: bool) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&comando_panscan(ativo))?;
    Ok(())
}

/// Indica se o panscan deve preencher a área do player.
///
/// O preenchimento corta o excesso da imagem; só vale a pena quando a
/// diferença entre a proporção do vídeo e a da área é pequena (por exemplo,
/// a faixa ocupada pela barra de controles em tela cheia). Vídeos com
/// proporção muito diferente (4:3 numa tela 16:9, por exemplo) mantêm as
/// barras para não perder conteúdo.
pub(crate) fn deve_preencher(video_aspect: Option<f64>, area_aspect: Option<f64>) -> bool {
    let (Some(video), Some(area)) = (video_aspect, area_aspect) else {
        return false;
    };
    if !video.is_finite() || !area.is_finite() || video <= 0.0 || area <= 0.0 {
        return false;
    }
    let razao = video / area;
    (0.85..=1.15).contains(&razao)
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

/// Volume inicial salvo nas preferências (0 a 130), usado ao iniciar o mpv.
pub fn volume_inicial() -> u32 {
    crate::biblioteca::carregar_preferencias()
        .volume
        .unwrap_or(100.0)
        .clamp(0.0, 130.0)
        .round() as u32
}

/// Ajusta o volume (0 a 130).
pub fn definir_volume(volume: u32) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("set_property"), json!("volume"), json!(volume)])?;
    Ok(())
}

/// Avança/retrocede relativo (segundos; negativo volta).
pub fn buscar_relativo(segundos: f64) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[json!("seek"), json!(segundos), json!("relative")])?;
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

/// Adiciona um arquivo de legenda externo e o seleciona no mpv.
///
/// Como o download pode terminar antes de o mpv carregar o vídeo, tenta
/// novamente por alguns segundos até o comando ser aceito.
pub fn adicionar_legenda(caminho: &Path) -> Result<(), Erro> {
    let caminho = caminho.to_string_lossy().to_string();
    let mut ultimo_erro = None;

    for tentativa in 0..100 {
        let resultado = (|| {
            let mut conexao = Conexao::conectar()?;
            conexao.comando(&[json!("sub-add"), json!(caminho), json!("select")])?;
            conexao.comando(&[json!("set_property"), json!("sub-visibility"), json!(true)])?;
            Ok(())
        })();

        match resultado {
            Ok(()) => return Ok(()),
            Err(erro) => {
                ultimo_erro = Some(erro);
                if tentativa < 99 {
                    thread::sleep(Duration::from_millis(200));
                }
            }
        }
    }

    Err(ultimo_erro.unwrap_or_else(|| Erro::PlayerIndisponivel {
        motivo: "não foi possível aplicar a legenda no mpv".to_string(),
    }))
}

/// Liga/desliga a exibição das legendas no player.
pub fn definir_legendas_visiveis(visivel: bool) -> Result<(), Erro> {
    let mut conexao = Conexao::conectar()?;
    conexao.comando(&[
        json!("set_property"),
        json!("sub-visibility"),
        json!(visivel),
    ])?;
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

pub(crate) fn validar_url(url: &str) -> Result<(), Erro> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(())
    } else {
        Err(Erro::ArgumentoInvalido(format!(
            "URL inválida: {url} (use http:// ou https://)"
        )))
    }
}

/// Conexão de curta duração com o socket IPC do mpv.
pub(crate) struct Conexao {
    escrita: UnixStream,
    leitura: BufReader<UnixStream>,
    proximo_id: u64,
}

impl Conexao {
    pub(crate) fn conectar() -> Result<Self, Erro> {
        Self::conectar_com_limite(Some(TEMPO_LIMITE_IPC))
    }

    /// Conexão do observador: sem tempo limite de leitura, porque o mpv pode
    /// ficar longos períodos sem emitir eventos enquanto um vídeo toca.
    pub(crate) fn conectar_observador() -> Result<Self, Erro> {
        Self::conectar_com_limite(None)
    }

    pub(crate) fn conectar_com_limite(limite: Option<Duration>) -> Result<Self, Erro> {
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
    pub(crate) fn comando(&mut self, partes: &[Value]) -> Result<Value, Erro> {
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
    pub(crate) fn enviar(&mut self, partes: &[Value]) -> Result<(), Erro> {
        self.enviar_com_id(partes, None)
    }

    pub(crate) fn enviar_com_id(&mut self, partes: &[Value], id: Option<u64>) -> Result<(), Erro> {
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

    pub(crate) fn ler_mensagem(&mut self) -> Result<Option<Value>, Erro> {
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
    pub(crate) fn observar(&mut self, propriedades: &[(&str, u64)]) -> Result<(), Erro> {
        for (nome, id) in propriedades {
            self.enviar_com_id(&[json!("observe_property"), json!(*id), json!(*nome)], None)?;
        }

        Ok(())
    }

    /// Lê eventos do mpv até a conexão fechar, repassando-os ao chamador.
    ///
    /// Mudanças de posição são limitadas a uma por `INTERVALO_TEMPO` para não
    /// inundar a interface; as demais propriedades são enviadas na hora.
    pub(crate) fn acompanhar<F>(
        &mut self,
        estado: &mut EstadoPlayer,
        callback: &F,
    ) -> Result<(), Erro>
    where
        F: Fn(EventoPlayer),
    {
        let mut ultimo_envio = Instant::now();
        let mut ultimo_mouse = Instant::now();

        loop {
            let Some(mensagem) = self.ler_mensagem()? else {
                return Ok(());
            };

            let Some(evento) = interpretar_mensagem(&mensagem, estado) else {
                continue;
            };

            if matches!(evento, EventoPlayer::AtividadeMouse) {
                if ultimo_mouse.elapsed() < INTERVALO_MOUSE {
                    continue;
                }
                ultimo_mouse = Instant::now();
                callback(evento);
                continue;
            }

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
    pub(crate) fn consultar(&mut self, propriedade: &str) -> Result<Option<Value>, Erro> {
        match self.comando(&[json!("get_property"), json!(propriedade)]) {
            Ok(valor) => Ok(Some(valor)),
            Err(Erro::ComandoRejeitado { .. }) => Ok(None),
            Err(erro) => Err(erro),
        }
    }
}

pub(crate) fn descrever(partes: &[Value]) -> String {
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

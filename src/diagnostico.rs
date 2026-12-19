// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::fmt::Write as _;

use crate::erro::Erro;
use crate::{comando, configuracao, player, youtube, ytdlp};

/// Monta o relatório de dependências externas e do ambiente usado pelo player.
pub fn relatorio() -> String {
    let mut saida = String::new();
    let _ = writeln!(saida, "RustTube {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(saida);

    let versao_ytdlp = ytdlp::versao();
    match &versao_ytdlp {
        Ok(versao) => {
            let _ = writeln!(saida, "yt-dlp: {versao}");
            if let Some(aviso) = ytdlp::avaliar_versao(versao) {
                let _ = writeln!(saida, "aviso: {aviso}");
            }
        }
        Err(erro @ Erro::ProgramaNaoEncontrado { .. }) => {
            let _ = writeln!(saida, "yt-dlp: não encontrado ({erro})");
        }
        Err(erro) => {
            let _ = writeln!(saida, "yt-dlp: erro ({erro})");
        }
    }
    escrever_dependencia(&mut saida, "mpv", player::versao());
    escrever_dependencia(&mut saida, "curl", versao_curl());
    escrever_dependencia(
        &mut saida,
        "deno (JS p/ yt-dlp)",
        versao_simples("deno", &["--version"]),
    );
    escrever_dependencia(
        &mut saida,
        "node (JS p/ yt-dlp)",
        versao_simples("node", &["--version"]),
    );
    let qjs = comando::capturar("sh", &["-lc", "command -v qjs"])
        .map(|p| format!("encontrado ({})", p.trim()))
        .map_err(|_| Erro::ProgramaNaoEncontrado {
            programa: "qjs".to_string(),
            fonte: std::io::Error::new(std::io::ErrorKind::NotFound, "não encontrado"),
        });
    escrever_dependencia(&mut saida, "qjs (QuickJS p/ yt-dlp)", qjs);

    let _ = writeln!(saida);
    escrever_ambiente(&mut saida);

    saida
}

/// Mostra as dependências externas e o ambiente usado pelo player.
pub fn executar() -> Result<(), Erro> {
    print!("{}", relatorio());
    Ok(())
}

fn escrever_dependencia(saida: &mut String, nome: &str, resultado: Result<String, Erro>) {
    match resultado {
        Ok(versao) => {
            let _ = writeln!(saida, "{nome}: {versao}");
        }
        Err(erro @ Erro::ProgramaNaoEncontrado { .. }) => {
            let _ = writeln!(saida, "{nome}: não encontrado ({erro})");
        }
        Err(erro) => {
            let _ = writeln!(saida, "{nome}: erro ({erro})");
        }
    }
}

fn versao_curl() -> Result<String, Erro> {
    versao_simples("curl", &["--version"])
}

fn versao_simples(programa: &str, args: &[&str]) -> Result<String, Erro> {
    let saida = comando::capturar(programa, args)?;
    Ok(saida
        .lines()
        .next()
        .unwrap_or("versão desconhecida")
        .trim()
        .to_string())
}

fn escrever_ambiente(saida: &mut String) {
    let _ = writeln!(
        saida,
        "socket do mpv: {}",
        player::caminho_socket().display()
    );
    let _ = writeln!(saida, "log do mpv: {}", player::caminho_log().display());
    let _ = writeln!(
        saida,
        "miniaturas: {}",
        youtube::caminho_miniaturas().display()
    );
    let _ = writeln!(
        saida,
        "configuração: {}",
        configuracao::caminho_configuracao().display()
    );

    if configuracao::tem_chave_youtube() {
        let _ = writeln!(saida, "API do YouTube: configurada (chave oculta)");

        if configuracao::permissao_restrita() == Some(false) {
            let _ = writeln!(
                saida,
                "aviso: {} deveria ter permissão 600",
                configuracao::caminho_configuracao().display()
            );
        }
    } else {
        let _ = writeln!(
            saida,
            "API do YouTube: não configurada (busca usará yt-dlp)"
        );
    }

    let ytdlp_opts = configuracao::ytdlp_raw_options_status();
    let _ = writeln!(saida, "yt-dlp opções extras: {ytdlp_opts}");
    if ytdlp_opts == "não configuradas" {
        let _ = writeln!(
            saida,
            "dica: se o YouTube pedir anti-bot, configure ytdlp_raw_options (ex.: cookies-from-browser=firefox)"
        );
    }
    let _ = writeln!(saida, "qualidade de vídeo: {}", player::qualidade_atual());

    let uso = youtube::uso_api();
    let _ = writeln!(saida);
    let _ = writeln!(saida, "Uso da API nesta sessão (estimado):");
    let _ = writeln!(saida, "  buscas (search.list): {}", uso.buscas);
    let _ = writeln!(
        saida,
        "  detalhes (videos.list por ID): {}",
        uso.detalhes_videos
    );
    let _ = writeln!(saida, "  outras listagens: {}", uso.listagens);
    let _ = writeln!(
        saida,
        "  cota (modelo granular): bucket geral 10.000 unidades/dia; search.list tem bucket próprio de 100 chamadas/dia (1 unidade por chamada)."
    );

    let sessao = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "desconhecida".to_string());
    let _ = writeln!(saida, "sessão gráfica: {sessao}");
    let backend = crate::embutido::backend_grafico();
    let _ = writeln!(saida, "backend gráfico: {}", backend.rotulo());
    let _ = writeln!(saida, "embed de vídeo: {}", backend.modo_embed());
    let _ = writeln!(
        saida,
        "fallback de busca: yt-dlp (se a API falhar ou a cota acabar)"
    );
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use crate::erro::Erro;
use crate::{comando, configuracao, player, youtube, ytdlp};

/// Mostra as dependências externas e o ambiente usado pelo player.
pub fn executar() -> Result<(), Erro> {
    println!("RustTube {}", env!("CARGO_PKG_VERSION"));
    println!();

    let versao_ytdlp = ytdlp::versao();
    match &versao_ytdlp {
        Ok(versao) => {
            println!("yt-dlp: {versao}");
            if let Some(aviso) = ytdlp::avaliar_versao(versao) {
                println!("aviso: {aviso}");
            }
        }
        Err(erro @ Erro::ProgramaNaoEncontrado { .. }) => {
            println!("yt-dlp: não encontrado ({erro})");
        }
        Err(erro) => println!("yt-dlp: erro ({erro})"),
    }
    imprimir_dependencia("mpv", player::versao());
    imprimir_dependencia("curl", versao_curl());
    imprimir_dependencia(
        "deno (JS p/ yt-dlp)",
        versao_simples("deno", &["--version"]),
    );
    imprimir_dependencia(
        "node (JS p/ yt-dlp)",
        versao_simples("node", &["--version"]),
    );
    let qjs = comando::capturar("sh", &["-lc", "command -v qjs"])
        .map(|p| format!("encontrado ({})", p.trim()))
        .map_err(|_| Erro::ProgramaNaoEncontrado {
            programa: "qjs".to_string(),
            fonte: std::io::Error::new(std::io::ErrorKind::NotFound, "não encontrado"),
        });
    imprimir_dependencia("qjs (QuickJS p/ yt-dlp)", qjs);

    println!();
    imprimir_ambiente();

    Ok(())
}

fn imprimir_dependencia(nome: &str, resultado: Result<String, Erro>) {
    match resultado {
        Ok(versao) => println!("{nome}: {versao}"),
        Err(erro @ Erro::ProgramaNaoEncontrado { .. }) => {
            println!("{nome}: não encontrado ({erro})")
        }
        Err(erro) => println!("{nome}: erro ({erro})"),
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

fn imprimir_ambiente() {
    println!("socket do mpv: {}", player::caminho_socket().display());
    println!("log do mpv: {}", player::caminho_log().display());
    println!("miniaturas: {}", youtube::caminho_miniaturas().display());
    println!(
        "configuração: {}",
        configuracao::caminho_configuracao().display()
    );

    if configuracao::tem_chave_youtube() {
        println!("API do YouTube: configurada (chave oculta)");

        if configuracao::permissao_restrita() == Some(false) {
            println!(
                "aviso: {} deveria ter permissão 600",
                configuracao::caminho_configuracao().display()
            );
        }
    } else {
        println!("API do YouTube: não configurada (busca usará yt-dlp)");
    }

    let ytdlp_opts = configuracao::ytdlp_raw_options_status();
    println!("yt-dlp opções extras: {ytdlp_opts}");
    if ytdlp_opts == "não configuradas" {
        println!("dica: se o YouTube pedir anti-bot, configure ytdlp_raw_options (ex.: cookies-from-browser=firefox)");
    }
    println!("qualidade de vídeo: {}", player::qualidade_atual());

    let uso = youtube::uso_api();
    println!();
    println!("Uso da API nesta sessão (estimado):");
    println!("  buscas (search.list): {}", uso.buscas);
    println!("  detalhes (videos.list por ID): {}", uso.detalhes_videos);
    println!("  outras listagens: {}", uso.listagens);
    println!("  observação: search.list tem bucket próprio de 100 buscas/dia.");

    let sessao = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "desconhecida".to_string());
    println!("sessão gráfica: {sessao}");
    println!("fallback de busca: yt-dlp (se a API falhar ou a cota acabar)");
}

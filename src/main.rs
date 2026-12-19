// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

mod biblioteca;
mod comando;
mod configuracao;
mod diagnostico;
mod embutido;
mod erro;
mod fonte;
mod formato;
mod interface;
mod player;
mod sponsorblock;
mod sugestoes;
mod video;
mod youtube;
mod ytdlp;

use std::process::ExitCode;

use crate::video::VideoResumo;

fn main() -> ExitCode {
    match executar() {
        Ok(()) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("erro: {erro}");
            ExitCode::FAILURE
        }
    }
}

fn executar() -> Result<(), erro::Erro> {
    let mut argumentos = std::env::args().skip(1);
    let comando = argumentos.next();

    match comando.as_deref() {
        None | Some("ajuda") | Some("--ajuda") | Some("-h") => {
            imprimir_ajuda();
            Ok(())
        }
        Some("versao") | Some("--versao") | Some("-V") => {
            println!("RustTube {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("diagnostico") => diagnostico::executar(),
        Some("atualizar") => executar_atualizar(argumentos.next().as_deref()),
        Some("interface") | Some("janela") => interface::executar(),
        Some("buscar") => {
            let termo = argumentos.collect::<Vec<_>>().join(" ");
            executar_busca(&termo)
        }
        Some("tendencias") | Some("alta") => executar_tendencias(argumentos.next()),
        Some("categorias") => executar_categorias(),
        Some("tocar") => {
            let url = argumentos.next().unwrap_or_default();
            executar_tocar(&url)
        }
        Some("pausar") => {
            player::definir_pausa(true)?;
            println!("pausado");
            Ok(())
        }
        Some("continuar") => {
            player::definir_pausa(false)?;
            println!("tocando");
            Ok(())
        }
        Some("alternar-pausa") | Some("alternar") => {
            let pausado = player::alternar_pausa()?;
            println!("{}", if pausado { "pausado" } else { "tocando" });
            Ok(())
        }
        Some("avancar") => {
            let segundos = segundos_do_argumento(argumentos.next())?;
            player::mover(segundos)?;
            println!("avançando {segundos} s");
            Ok(())
        }
        Some("voltar") => {
            let segundos = segundos_do_argumento(argumentos.next())?;
            player::mover(-segundos)?;
            println!("voltando {segundos} s");
            Ok(())
        }
        Some("volume") => executar_volume(argumentos.next()),
        Some("status") => executar_status(),
        Some("parar") => {
            player::parar()?;
            println!("vídeo parado; o mpv segue aberto");
            Ok(())
        }
        Some("sair") => {
            player::sair()?;
            println!("mpv encerrado");
            Ok(())
        }
        Some("baixar") => {
            let url = argumentos
                .next()
                .ok_or_else(|| erro::Erro::ArgumentoAusente("baixar <url>".to_string()))?;
            executar_baixar(&url)
        }
        Some(desconhecido) => Err(erro::Erro::ComandoDesconhecido(desconhecido.to_string())),
    }
}

fn executar_busca(termo: &str) -> Result<(), erro::Erro> {
    let termo = termo.trim();

    if termo.is_empty() {
        return Err(erro::Erro::ArgumentoAusente("buscar <termo>".to_string()));
    }

    let videos = fonte::buscar(termo, ytdlp::LIMITE_PADRAO)?;
    imprimir_videos(&videos, termo);

    Ok(())
}

fn executar_categorias() -> Result<(), erro::Erro> {
    let categorias = youtube::categorias_video(youtube::REGIAO_PADRAO, "pt_BR")?;
    if categorias.is_empty() {
        println!("nenhuma categoria encontrada");
        return Ok(());
    }
    for c in categorias {
        let marca = if c.atribuivel {
            "atribuível"
        } else {
            "somente leitura"
        };
        println!("{}	{} ({marca})", c.id, c.titulo);
    }
    Ok(())
}

fn executar_baixar(url: &str) -> Result<(), erro::Erro> {
    let dir = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let destino = std::path::PathBuf::from(dir)
        .join("Vídeos")
        .join("RustTube");
    std::fs::create_dir_all(&destino).map_err(|e| erro::Erro::Ambiente {
        descricao: format!("criar {}", destino.display()),
        fonte: e,
    })?;
    let saida = destino.join("%(title)s [%(id)s].%(ext)s");
    println!("Baixando para {} ...", destino.display());
    let status = std::process::Command::new("yt-dlp")
        .arg("-f")
        .arg("bv*[height<=720][vcodec^=avc1]+ba/b[height<=720]/best")
        .arg("-o")
        .arg(&saida)
        .arg("--")
        .arg(url)
        .status()
        .map_err(|e| erro::Erro::FalhaAoExecutar {
            programa: "yt-dlp".to_string(),
            fonte: e,
        })?;
    if status.success() {
        println!("Download concluído.");
        Ok(())
    } else {
        Err(erro::Erro::ComandoFalhou {
            programa: "yt-dlp".to_string(),
            codigo: status.code(),
            saida_erro: "falha no download".to_string(),
        })
    }
}

fn executar_atualizar(_confirmacao: Option<&str>) -> Result<(), erro::Erro> {
    println!("RustTube {} (compilação local)", env!("CARGO_PKG_VERSION"));
    println!();
    println!("Este projeto é atualizado pelo código-fonte (sem releases binárias).");
    println!("Para atualizar, no diretório do projeto:");
    println!("  git pull");
    println!("  cargo build --release");
    Ok(())
}

/// Interpreta e valida o limite opcional de `rusttube tendencias`.
fn limite_tendencias(valor: Option<String>) -> Result<usize, erro::Erro> {
    let limite = match valor {
        None => 12,
        Some(texto) => texto.parse::<usize>().map_err(|_| {
            erro::Erro::ArgumentoInvalido(format!("limite inválido: {texto} (use 1 a 50)"))
        })?,
    };

    if !(1..=50).contains(&limite) {
        return Err(erro::Erro::ArgumentoInvalido(format!(
            "limite fora da faixa: {limite} (use 1 a 50)"
        )));
    }

    Ok(limite)
}

fn executar_tendencias(valor: Option<String>) -> Result<(), erro::Erro> {
    let limite = limite_tendencias(valor)?;
    let videos = fonte::tendencias(limite)?;
    imprimir_videos(&videos, "Em alta no Brasil");

    Ok(())
}

fn imprimir_videos(videos: &[VideoResumo], origem: &str) {
    if videos.is_empty() {
        println!("nenhum resultado para: {origem}");
        return;
    }

    let quantidade = if videos.len() == 1 {
        "1 resultado".to_string()
    } else {
        format!("{} resultados", videos.len())
    };

    println!("{quantidade} para \"{origem}\":");
    println!();

    for (indice, video) in videos.iter().enumerate() {
        let canal = video.canal.as_deref().unwrap_or("canal desconhecido");
        let duracao = if video.ao_vivo {
            "AO VIVO".to_string()
        } else {
            formato::duracao(video.duracao_segundos)
        };

        println!("{}. {}", indice + 1, video.titulo);
        println!(
            "   {canal} · {duracao} · {}",
            formato::visualizacoes(video.visualizacoes)
        );

        if let Some(publicado) = video
            .publicado_em
            .as_deref()
            .and_then(formato::tempo_relativo)
        {
            println!("   publicado {publicado}");
        }

        println!("   {}", video.url);
        println!();
    }
}

fn executar_tocar(url: &str) -> Result<(), erro::Erro> {
    let url = url.trim();

    if url.is_empty() {
        return Err(erro::Erro::ArgumentoAusente("tocar <url>".to_string()));
    }

    player::tocar(url)?;
    println!("tocando: {url}");
    println!(
        "controles: pausar | continuar | avancar [s] | voltar [s] | volume [0-100] | status | parar | sair"
    );

    Ok(())
}

fn executar_volume(valor: Option<String>) -> Result<(), erro::Erro> {
    match valor {
        None => {
            println!("volume atual: {:.0}", player::consultar_volume()?);
            Ok(())
        }
        Some(texto) => {
            let volume: u32 = texto.parse().map_err(|_| {
                erro::Erro::ArgumentoInvalido(format!("volume inválido: {texto} (use 0 a 100)"))
            })?;

            if volume > 100 {
                return Err(erro::Erro::ArgumentoInvalido(format!(
                    "volume fora da faixa: {volume} (use 0 a 100)"
                )));
            }

            player::definir_volume(volume)?;
            println!("volume: {volume}");
            Ok(())
        }
    }
}

fn executar_status() -> Result<(), erro::Erro> {
    let estado = player::estado()?;

    if estado.ocioso {
        if estado.fim {
            println!("mpv ocioso — fim do vídeo");
        } else {
            println!("mpv ocioso (nenhum vídeo carregado)");
        }
        return Ok(());
    }

    println!(
        "título: {}",
        estado.titulo.as_deref().unwrap_or("desconhecido")
    );
    println!(
        "posição: {}",
        posicao_formatada(estado.posicao, estado.duracao)
    );
    println!(
        "estado: {}",
        if estado.pausado { "pausado" } else { "tocando" }
    );

    if let Some(volume) = estado.volume {
        println!("volume: {volume:.0}");
    }

    Ok(())
}

fn posicao_formatada(posicao: Option<f64>, duracao: Option<f64>) -> String {
    let Some(posicao) = posicao else {
        return "desconhecida".to_string();
    };

    let atual = formato::duracao(Some(posicao.max(0.0) as u64));

    match duracao {
        Some(duracao) => format!(
            "{atual} / {}",
            formato::duracao(Some(duracao.max(0.0) as u64))
        ),
        None => atual,
    }
}

fn segundos_do_argumento(valor: Option<String>) -> Result<f64, erro::Erro> {
    let Some(texto) = valor else {
        return Ok(10.0);
    };

    let segundos: f64 = texto
        .parse()
        .map_err(|_| erro::Erro::ArgumentoInvalido(format!("segundos inválidos: {texto}")))?;

    if !segundos.is_finite() || segundos <= 0.0 {
        return Err(erro::Erro::ArgumentoInvalido(format!(
            "segundos devem ser positivos: {texto}"
        )));
    }

    Ok(segundos)
}

fn imprimir_ajuda() {
    println!(
        "\
RustTube — player de YouTube leve

Uso:
  rusttube <comando>

Busca:
  buscar <termo>        busca vídeos (API do YouTube, com fallback para yt-dlp)
  tendencias [n]        lista os vídeos em alta no Brasil (1 a 50, padrão 12)
  categorias            lista categorias de vídeo da API (região BR)

Reprodução:
  tocar <url>           toca a URL no mpv (inicia o player se preciso)
  pausar                pausa o vídeo atual
  continuar             retoma o vídeo atual
  alternar-pausa        alterna entre pausado e tocando
  avancar [segundos]    avança (padrão: 10 s)
  voltar [segundos]     volta (padrão: 10 s)
  volume [0-100]        define o volume; sem valor, mostra o atual
  status                mostra título, posição, estado e volume
  parar                 para o vídeo e deixa o mpv ocioso
  sair                  encerra o mpv
  baixar <url>          baixa o vídeo (sob demanda) em ~/Vídeos/RustTube

Sistema:
  interface             abre a janela gráfica (Qt6/QML)
  diagnostico           mostra yt-dlp, mpv, API do YouTube e ambiente
  atualizar             mostra como atualizar (compilar da fonte)
  ajuda                 mostra esta ajuda
  versao                mostra a versão"
    );
}

#[cfg(test)]
mod testes {
    use super::{limite_tendencias, segundos_do_argumento};
    use crate::erro::Erro;

    #[test]
    fn tendencias_padrao_e_limites_validos() {
        assert_eq!(limite_tendencias(None).unwrap(), 12);
        assert_eq!(limite_tendencias(Some("1".into())).unwrap(), 1);
        assert_eq!(limite_tendencias(Some("50".into())).unwrap(), 50);
    }

    #[test]
    fn tendencias_rejeita_limites_invalidos() {
        for texto in ["", "abc", "0", "51", "-1", "1.5"] {
            assert!(
                matches!(
                    limite_tendencias(Some(texto.into())),
                    Err(Erro::ArgumentoInvalido(_))
                ),
                "deveria rejeitar: {texto}"
            );
        }
    }

    #[test]
    fn segundos_padrao_e_validos() {
        assert_eq!(segundos_do_argumento(None).unwrap(), 10.0);
        assert_eq!(segundos_do_argumento(Some("7".into())).unwrap(), 7.0);
        assert_eq!(segundos_do_argumento(Some("2.5".into())).unwrap(), 2.5);
    }

    #[test]
    fn segundos_rejeita_valores_invalidos() {
        for texto in ["abc", "0", "-3", "NaN", "inf"] {
            assert!(
                matches!(
                    segundos_do_argumento(Some(texto.into())),
                    Err(Erro::ArgumentoInvalido(_))
                ),
                "deveria rejeitar: {texto}"
            );
        }
    }
}

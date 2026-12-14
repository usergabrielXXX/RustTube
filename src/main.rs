// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

mod atualizacao;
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
#[allow(dead_code)]
mod youtube_account;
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
        Some("conta") => executar_conta(argumentos.next().as_deref(), argumentos),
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
    let categorias = youtube::categorias_video(youtube::REGIAO_PADRAO)?;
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

fn executar_atualizar(confirmacao: Option<&str>) -> Result<(), erro::Erro> {
    println!("Verificando atualizações em https://github.com/usergabrielXXX/RustTube/releases ...");
    match atualizacao::verificar()? {
        None => {
            println!(
                "Você já está na versão mais recente ({}).",
                env!("CARGO_PKG_VERSION")
            );
        }
        Some(a) => {
            println!(
                "Nova versão disponível: {} (atual: {})",
                a.versao_nova, a.versao_atual
            );
            println!("Release: {}", a.url);
            if let Some(deb) = &a.asset_deb {
                println!("Pacote: {deb}");
                if let Some(s) = &a.asset_sha256 {
                    println!("SHA-256: {s}");
                }
                if let Some(s) = &a.asset_asc {
                    println!("Assinatura: {s} (verificada se disponível)");
                }
                let confirmado = matches!(confirmacao, Some("--sim" | "--yes" | "-y"));
                if !confirmado {
                    println!();
                    println!("Nenhuma instalação foi feita.");
                    println!("Revise a release e rode: rusttube atualizar --sim");
                    return Ok(());
                }
                println!("Baixando e instalando pacote .deb (com verificação SHA-256)...");
                atualizacao::instalar_deb_verificado_com_assinatura(
                    deb,
                    a.asset_sha256.as_deref(),
                    a.asset_asc.as_deref(),
                )?;
                println!("Atualização instalada. Reinicie o RustTube.");
            } else {
                println!("Nenhum .deb encontrado na release. Baixe manualmente.");
            }
        }
    }
    Ok(())
}

fn executar_tendencias(valor: Option<String>) -> Result<(), erro::Erro> {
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

fn executar_conta(
    sub: Option<&str>,
    mut resto: std::iter::Skip<std::env::Args>,
) -> Result<(), erro::Erro> {
    use youtube_account::{AvaliacaoVideo, ContaYoutube, ESCOPO_GERENCIAMENTO, ESCOPO_LEITURA};
    let conta = ContaYoutube::novo();
    match sub {
        Some("entrar") => {
            // Escopo de gerenciamento cobre leitura+escrita (installed apps não suportam incremental).
            let escopos = vec![ESCOPO_GERENCIAMENTO.to_string(), ESCOPO_LEITURA.to_string()];
            conta.entrar(escopos).map_err(map_erro_conta)?;
            match conta.conta_atual() {
                Ok(Some(info)) => println!("Conta conectada: {} ({})", info.titulo, info.id_canal),
                Ok(None) => println!("Login concluído, mas não foi possível ler o canal agora."),
                Err(e) => println!("Login concluído. Aviso ao ler canal: {e}"),
            }
            Ok(())
        }
        Some("sair") => {
            conta.sair().map_err(map_erro_conta)?;
            println!("Sessão local removida. (A autorização no Google pode continuar ativa até você revogar.)");
            Ok(())
        }
        Some("status") => match conta.conta_atual() {
            Ok(Some(info)) => {
                println!("Conectado: {} ({})", info.titulo, info.id_canal);
                Ok(())
            }
            Ok(None) => {
                println!("Sem conta conectada.");
                Ok(())
            }
            Err(e) => Err(map_erro_conta(e)),
        },
        Some("inscricoes") => {
            let pagina = resto.next();
            let r = conta
                .listar_inscricoes(pagina.as_deref())
                .map_err(map_erro_conta)?;
            for i in &r.itens {
                println!("{}	{}	{}", i.titulo_canal, i.id_canal, i.id_inscricao);
            }
            if let Some(p) = r.proxima_pagina {
                println!("(próxima página: {p})");
            }
            Ok(())
        }
        Some("inscrever") => {
            let id_canal = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente("conta inscrever <id_canal>".to_string())
            })?;
            conta.inscrever(&id_canal).map_err(map_erro_conta)?;
            println!("Inscrição criada para o canal {id_canal}.");
            Ok(())
        }
        Some("desinscrever") => {
            let id_inscricao = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente("conta desinscrever <id_inscricao>".to_string())
            })?;
            conta
                .cancelar_inscricao(&id_inscricao)
                .map_err(map_erro_conta)?;
            println!("Inscrição removida ({id_inscricao}).");
            Ok(())
        }
        Some("gostei") => {
            let id_video = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente("conta gostei <id_video>".to_string())
            })?;
            conta
                .avaliar_video(&id_video, AvaliacaoVideo::Gostei)
                .map_err(map_erro_conta)?;
            println!("Avaliação 'gostei' aplicada em {id_video}.");
            Ok(())
        }
        Some("remover-avaliacao") => {
            let id_video = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente("conta remover-avaliacao <id_video>".to_string())
            })?;
            conta
                .avaliar_video(&id_video, AvaliacaoVideo::Nenhuma)
                .map_err(map_erro_conta)?;
            println!("Avaliação removida de {id_video}.");
            Ok(())
        }
        Some("comentarios") => {
            let id_video = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente("conta comentarios <id_video> [pagina]".to_string())
            })?;
            let pagina = resto.next();
            let r = conta
                .listar_comentarios(&id_video, pagina.as_deref())
                .map_err(map_erro_conta)?;
            if r.itens.is_empty() {
                println!("Nenhum comentário encontrado.");
            }
            for c in &r.itens {
                println!("[{}] {}: {}", c.id, c.autor, c.texto);
            }
            if let Some(p) = r.proxima_pagina {
                println!("(próxima página: {p})");
            }
            Ok(())
        }
        Some("comentar") => {
            let id_video = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente("conta comentar <id_video> <texto...>".to_string())
            })?;
            let texto = resto.collect::<Vec<_>>().join(" ");
            if texto.trim().is_empty() {
                return Err(erro::Erro::ArgumentoAusente(
                    "conta comentar <id_video> <texto...>".to_string(),
                ));
            }
            let c = conta.comentar(&id_video, &texto).map_err(map_erro_conta)?;
            println!("Comentário publicado (id: {}).", c.id);
            Ok(())
        }
        Some("responder") => {
            let id_comentario = resto.next().ok_or_else(|| {
                erro::Erro::ArgumentoAusente(
                    "conta responder <id_comentario> <texto...>".to_string(),
                )
            })?;
            let texto = resto.collect::<Vec<_>>().join(" ");
            if texto.trim().is_empty() {
                return Err(erro::Erro::ArgumentoAusente(
                    "conta responder <id_comentario> <texto...>".to_string(),
                ));
            }
            let c = conta
                .responder_comentario(&id_comentario, &texto)
                .map_err(map_erro_conta)?;
            println!("Resposta publicada (id: {}).", c.id);
            Ok(())
        }
        _ => {
            println!(
                "Uso: rusttube conta <entrar|sair|status|inscricoes|inscrever|desinscrever|gostei|remover-avaliacao|comentarios|comentar|responder>"
            );
            println!("  entrar                         conecta conta Google (OAuth)");
            println!("  sair                           remove sessão local");
            println!("  status                         mostra conta conectada");
            println!("  inscricoes [pagina]            lista inscrições");
            println!("  inscrever <id_canal>           inscreve no canal");
            println!("  desinscrever <id_inscricao>    remove inscrição");
            println!("  gostei <id_video>              marca 'gostei'");
            println!("  remover-avaliacao <id_video>   remove avaliação");
            println!("  comentarios <id_video> [pag]   lista comentários");
            println!("  comentar <id_video> <texto>    publica comentário");
            println!("  responder <id_coment> <texto>  responde comentário");
            Ok(())
        }
    }
}

fn map_erro_conta(e: youtube_account::ErroConta) -> erro::Erro {
    erro::Erro::ArgumentoInvalido(e.to_string())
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

Conta Google (opcional):
  conta entrar          conecta conta Google (OAuth no navegador)
  conta sair            remove sessão local
  conta status          mostra a conta conectada
  conta inscricoes [p]  lista inscrições do canal
  conta inscrever <id_canal>        inscreve no canal
  conta desinscrever <id_inscricao> remove inscrição
  conta gostei <id_video>           marca \"gostei\" no vídeo
  conta remover-avaliacao <id_video> remove avaliação
  conta comentarios <id_video> [p]  lista comentários
  conta comentar <id_video> <texto> publica comentário
  conta responder <id_coment> <txt> responde comentário

Sistema:
  interface             abre a janela gráfica (Relm4/GTK4)
  diagnostico           mostra yt-dlp, mpv, API do YouTube e ambiente
  atualizar [--sim]     verifica atualização; com --sim instala o .deb verificado
  ajuda                 mostra esta ajuda
  versao                mostra a versão"
    );
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl JanelaPrincipal {
    /// Libera o guard de paginação somente quando a resposta pertence à carga
    /// que está em voo. Respostas antigas (geração diferente) não podem liberar
    /// uma paginação mais nova, mas também não podem deixar a flag presa.
    fn liberar_carregamento(&mut self, geracao: u64) {
        if self.carregando_mais && geracao == self.carregando_mais_geracao {
            self.carregando_mais = false;
        }
    }

    /// Processa as mensagens da interface (corpo original de `update`).
    pub(super) fn processar(&mut self, mensagem: Mensagem, sender: ComponentSender<Self>) {
        match mensagem {
            Mensagem::Buscar(termo) => {
                self.limpar_sugestoes();
                let termo = termo.trim().to_string();

                if termo.is_empty() {
                    self.carregar_tendencias(&sender);
                } else {
                    self.carregar_busca(termo, &sender);
                }
            }
            Mensagem::MostrarSugestoes => {
                if !self.sugestoes.is_empty() {
                    // A lista já corresponde ao texto atual: só reabre.
                    self.sugestoes_popover.popup();
                    return;
                }
                let termo = self.entrada_busca.text().trim().to_string();
                self.solicitar_sugestoes(termo, &sender);
            }
            Mensagem::FecharSugestoes => {
                // Cancela um autocomplete pendente para o dropdown não reabrir
                // sozinho depois de o usuário fechar ou trocar o foco.
                self.cancelar_debounce();
                self.geracao_sugestoes += 1;
                let pop = self.sugestoes_popover.clone();
                gtk::glib::idle_add_local_once(move || pop.popdown());
            }
            Mensagem::TextoBusca(texto) => {
                // Ao aceitar uma sugestão, o `set_text` emite `changed` duas
                // vezes (vazio e depois o texto final); suprime ambos.
                if let Some(alvo) = self.texto_suprimido.clone() {
                    if texto.trim().is_empty() {
                        return;
                    }
                    self.texto_suprimido = None;
                    if texto.trim() == alvo {
                        return;
                    }
                }

                let termo = texto.trim().to_string();
                self.solicitar_sugestoes(termo, &sender);
            }
            Mensagem::SugestoesRecebidas {
                geracao,
                termo,
                sugestoes,
            } => {
                if geracao != self.geracao_sugestoes {
                    return;
                }
                if self.entrada_busca.text().trim() != termo {
                    return;
                }

                // Falha do endpoint público é silenciosa: mantém os recentes
                // que já estão na tela.
                let Ok(remotas) = sugestoes else {
                    return;
                };

                let mut itens = buscas_compativeis(&termo)
                    .into_iter()
                    .take(3)
                    .map(Sugestao::Recente)
                    .collect::<Vec<_>>();
                let mut vistos = itens
                    .iter()
                    .map(|item| item.texto().to_lowercase())
                    .collect::<Vec<_>>();

                for remota in remotas {
                    let chave = remota.to_lowercase();
                    if vistos.contains(&chave) {
                        continue;
                    }
                    vistos.push(chave);
                    itens.push(Sugestao::Remota(remota));
                }
                itens.truncate(sugestoes::LIMITE_EXIBICAO);

                self.definir_sugestoes(itens, &sender);
            }
            Mensagem::AceitarSugestao(texto) => {
                self.geracao_sugestoes += 1;
                self.limpar_sugestoes();

                if self.entrada_busca.text() != texto {
                    self.texto_suprimido = Some(texto.clone());
                    self.entrada_busca.set_text(&texto);
                    self.entrada_busca.set_position(-1);
                }
                self.carregar_busca(texto, &sender);
            }
            Mensagem::RemoverBuscaRecente(texto) => {
                if let Err(erro) = biblioteca::remover_busca(&texto) {
                    self.mostrar_erro("Falha ao remover busca", &erro);
                    return;
                }

                self.sugestoes
                    .retain(|item| !matches!(item, Sugestao::Recente(t) if t == &texto));
                let itens = self.sugestoes.clone();
                self.definir_sugestoes(itens, &sender);
                self.mostrar_toast("Busca removida do histórico.");
                self.entrada_busca.grab_focus();
            }
            Mensagem::CarregarTendencias => self.carregar_tendencias(&sender),
            Mensagem::Resultados {
                geracao,
                videos,
                anexar,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.geracao {
                    return;
                }

                match videos {
                    Ok((videos, proxima_pagina)) => {
                        self.exibir_resultados(videos, proxima_pagina, anexar, &sender)
                    }
                    Err(erro) => self.mostrar_erro("Não foi possível carregar", &erro),
                }
            }
            Mensagem::MiniaturasProntas { geracao } => {
                if geracao == self.geracao {
                    self.atualizar_miniaturas(&sender);
                }
            }
            Mensagem::CarregarMais => {
                if self.proxima_pagina.is_some() && !self.carregando_mais {
                    self.carregando_mais = true;
                    self.carregando_mais_geracao = self.geracao;
                    if self.modo_playlists_canal {
                        let Some(canal_id) = self.canal_atual.clone() else {
                            self.carregando_mais = false;
                            return;
                        };
                        let Some(pagina) = self.proxima_pagina.clone() else {
                            self.carregando_mais = false;
                            return;
                        };
                        let geracao = self.geracao;
                        let sender_pl = sender.clone();
                        thread::spawn(move || {
                            let playlists =
                                youtube::playlists_do_canal_pagina(&canal_id, 25, Some(&pagina))
                                    .map_err(|e| e.to_string());
                            let _ =
                                sender_pl
                                    .input_sender()
                                    .send(Mensagem::PlaylistsCanalCarregadas {
                                        geracao,
                                        canal_id,
                                        playlists,
                                        anexar: true,
                                    });
                        });
                    } else {
                        self.carregar_consulta(true, &sender);
                    }
                }
            }
            Mensagem::ReflowGrade => {
                self.reflow_grade();
            }
            Mensagem::AlternarBarraLateral => {
                self.barra_lateral_recolhida = !self.barra_lateral_recolhida;
                self.aplicar_estado_barra_lateral();
                self.salvar_preferencias();
                // A largura disponível muda sem redimensionar a janela.
                let sender_reflow = sender.clone();
                gtk::glib::idle_add_local_once(move || {
                    let _ = sender_reflow.input_sender().send(Mensagem::ReflowGrade);
                    let _ = sender_reflow.input_sender().send(Mensagem::AjustarVideo);
                });
            }
            Mensagem::AbrirVideo { url, titulo, canal } => {
                let id = self
                    .videos
                    .iter()
                    .chain(self.fila_manual.iter())
                    .find(|v| v.url == url)
                    .map(|v| v.id.clone())
                    .or_else(|| sponsorblock::id_de_url(&url))
                    .unwrap_or_else(|| url.clone());
                if let Some(posicao) = biblioteca::posicao_video(&id) {
                    self.salvar_posicao_atual();
                    dialogos::mostrar_retomar_video(
                        &self.janela,
                        &sender,
                        url,
                        titulo,
                        canal,
                        posicao.segundos,
                    );
                    return;
                }
                enviar(
                    &sender,
                    Mensagem::IniciarVideo {
                        url,
                        titulo,
                        canal,
                        inicio: None,
                        tentativa: 0,
                    },
                );
            }
            Mensagem::IniciarVideo {
                url,
                titulo,
                canal,
                inicio,
                tentativa,
            } => {
                let retry = tentativa > 0;
                self.tentativas_reproducao = tentativa;
                if !retry {
                    self.salvar_posicao_atual();
                }
                self.preparar_barra();
                self.atualizar_estado(
                    &if retry {
                        format!("Tentando novamente: {titulo}")
                    } else {
                        format!("Abrindo no mpv: {titulo}")
                    },
                    false,
                );
                self.segmentos.clear();
                self.ultimo_salto = None;
                self.video_atual = sponsorblock::id_de_url(&url);
                self.url_atual = Some(url.clone());
                let video_encontrado = self
                    .videos
                    .iter()
                    .chain(self.fila_manual.iter())
                    .find(|v| v.url == url)
                    .cloned();
                self.canal_atual = video_encontrado.as_ref().and_then(|v| v.canal_id.clone());
                let video_hist = video_encontrado.unwrap_or(VideoResumo {
                    id: self.video_atual.clone().unwrap_or_else(|| url.clone()),
                    titulo: titulo.clone(),
                    canal: canal.clone(),
                    canal_id: self.canal_atual.clone(),
                    duracao_segundos: None,
                    visualizacoes: None,
                    publicado_em: None,
                    ao_vivo: false,
                    url: url.clone(),
                    miniatura: None,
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
                self.video_atual_resumo = Some(video_hist.clone());
                if inicio.is_none() && !retry {
                    let _ = biblioteca::limpar_posicao_video(&video_hist.id);
                }
                let _ = biblioteca::registrar_historico(&video_hist);
                self.video_hist_id = Some(video_hist.id.clone());
                if !retry && biblioteca::fila_remover(&mut self.fila_manual, &video_hist.id) {
                    self.salvar_fila_manual();
                    if self.modo_fila {
                        self.renderizar_fila(&sender);
                        self.atualizar_estado(&format!("Abrindo no mpv: {titulo}"), false);
                    }
                }
                self.posicao_atual =
                    inicio.map(|segundos| (segundos.max(0.0) as u64, video_hist.duracao_segundos));
                self.ultima_gravacao_posicao = std::time::Instant::now();
                if retry {
                    self.mostrar_toast("Falha transitória (403). Tentando novamente…");
                } else if let Some(segundos) = inicio {
                    self.mostrar_toast(&format!(
                        "Continuando de {}.",
                        formato::duracao(Some(segundos.max(0.0) as u64))
                    ));
                }

                if let Some(id) = self.video_atual.clone() {
                    let sender_sb = sender.clone();
                    thread::spawn(move || {
                        // Falha de rede não deve impedir a reprodução.
                        let segmentos = sponsorblock::buscar_segmentos(&id).unwrap_or_default();
                        enviar(
                            &sender_sb,
                            Mensagem::SponsorBlock {
                                video_id: id,
                                segmentos,
                            },
                        );
                    });
                }

                self.posicao_rolagem = self.rolagem.vadjustment().value();
                // Monta fila com os vídeos seguintes da lista atual.
                if let Some(pos) = self.videos.iter().position(|v| v.url == url) {
                    self.fila = self.videos.iter().skip(pos + 1).cloned().collect();
                }
                self.preparar_painel_assistindo(&video_hist);
                let wid = self.preparar_video_embutido();
                self.entrar_modo_player(&sender);
                self.iniciar_carregamento_legendas(&sender);

                // Carrega detalhes completos e comentários públicos (sem OAuth).
                if let Some(id) = self.video_atual.clone() {
                    let id_det = id.clone();
                    let sender_det = sender.clone();
                    std::thread::spawn(move || {
                        let video = youtube::detalhes(std::slice::from_ref(&id_det))
                            .ok()
                            .and_then(|mut v| v.pop());
                        let _ = sender_det
                            .input_sender()
                            .send(Mensagem::DetalhesVideoCarregados {
                                id: id_det,
                                video: Box::new(video),
                            });
                    });

                    let id_com = id.clone();
                    let sender_com = sender.clone();
                    let ordem = self.comentarios_ordem.clone();
                    std::thread::spawn(move || {
                        let comentarios =
                            youtube::listar_comentarios_publicos(&id_com, 20, None, &ordem)
                                .map_err(|e| e.to_string());
                        let _ = sender_com
                            .input_sender()
                            .send(Mensagem::ComentariosCarregados {
                                id: id_com,
                                comentarios,
                                anexar: false,
                            });
                    });
                }

                // Após a animação do revelador, realinha a janela do mpv.
                let sender_ajuste = sender.clone();
                gtk::glib::timeout_add_local_once(Duration::from_millis(250), move || {
                    let _ = sender_ajuste.input_sender().send(Mensagem::AjustarVideo);
                });

                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = match wid {
                        Some(wid) => player::tocar_embutido_com_inicio(&url, wid, inicio),
                        None => player::tocar_com_inicio(&url, inicio),
                    };
                    let _ = sender
                        .input_sender()
                        .send(Mensagem::Reproducao { titulo, resultado });
                });
            }
            Mensagem::Reproducao { titulo, resultado } => match resultado {
                Ok(()) => self.atualizar_estado(&format!("Tocando no mpv: {titulo}"), false),
                Err(erro) => {
                    self.mostrar_erro("Falha ao tocar", &erro);
                    self.video_hist_id = None;
                    self.video_atual_resumo = None;
                    self.posicao_atual = None;
                    self.revelador_video.set_reveal_child(false);
                    if let Some(video) = &self.video_embutido {
                        video.ocultar();
                    }
                    self.barra.revelador.set_reveal_child(false);
                    self.limpar_estado_legendas();
                    self.sair_modo_player(&sender);
                }
            },
            Mensagem::AlternarPausa => {
                self.executar_controle(&sender, || player::alternar_pausa().map(|_| ()));
            }
            Mensagem::AlternarAutoplay(ativo) => {
                self.autoplay_ativo = ativo;
                self.salvar_preferencias();
                self.mostrar_toast(if ativo {
                    "Reprodução automática ativada."
                } else {
                    "Reprodução automática desativada."
                });
            }
            Mensagem::AlternarLegendas(ativo) => {
                if self.legendas_ativo == ativo {
                    return;
                }
                self.legendas_ativo = ativo;
                self.salvar_preferencias();
                if ativo {
                    self.mostrar_toast("Legendas ativadas.");
                    self.iniciar_carregamento_legendas(&sender);
                } else {
                    self.geracao_legendas = self.geracao_legendas.wrapping_add(1);
                    if player::mpv_ativo() {
                        self.executar_controle(&sender, || {
                            player::definir_legendas_visiveis(false)
                        });
                    }
                    self.mostrar_toast("Legendas desativadas.");
                }
            }
            Mensagem::AbrirDialogoLegendas => {
                let Some(url) = self.url_atual.clone() else {
                    self.mostrar_toast("Abra um vídeo para escolher a faixa de legenda.");
                    return;
                };
                self.geracao_lista_legendas = self.geracao_lista_legendas.wrapping_add(1);
                let geracao = self.geracao_lista_legendas;
                self.mostrar_toast("Buscando faixas de legenda…");
                let sender_lista = sender.clone();
                thread::spawn(move || {
                    let legendas = ytdlp::listar_legendas(&url);
                    let _ = sender_lista
                        .input_sender()
                        .send(Mensagem::LegendasDisponiveis { geracao, legendas });
                });
            }
            Mensagem::LegendasDisponiveis { geracao, legendas } => {
                if geracao != self.geracao_lista_legendas {
                    return;
                }
                match legendas {
                    Ok(lista) if lista.is_empty() => {
                        self.mostrar_toast("Nenhuma faixa de legenda disponível.");
                    }
                    Ok(lista) => {
                        dialogos::mostrar_legendas(
                            &self.janela,
                            &lista,
                            self.legenda_idioma.as_deref(),
                            &sender,
                        );
                    }
                    Err(erro) => self.mostrar_erro("Falha ao listar legendas", &erro),
                }
            }
            Mensagem::DefinirIdiomaLegenda(idioma) => {
                self.legenda_idioma = idioma;
                self.legendas_ativo = true;
                if !self.barra.check_legendas.is_active() {
                    self.barra.check_legendas.set_active(true);
                }
                self.salvar_preferencias();
                self.iniciar_carregamento_legendas(&sender);
            }
            Mensagem::LegendasCarregadas { geracao, resultado } => {
                if geracao != self.geracao_legendas {
                    return;
                }
                match resultado {
                    Ok(resultado) if resultado.arquivos.is_empty() => {
                        self.mostrar_toast("Nenhuma legenda disponível para este vídeo.");
                    }
                    Ok(resultado) => {
                        let arquivos = resultado.arquivos;
                        let rotulo = resultado.rotulo;
                        let sender_aplicar = sender.clone();
                        thread::spawn(move || {
                            let mut resultado = Ok(());
                            for arquivo in &arquivos {
                                if let Err(erro) = player::adicionar_legenda(arquivo) {
                                    resultado = Err(erro);
                                    break;
                                }
                            }
                            if resultado.is_ok() {
                                resultado = player::definir_legendas_visiveis(true);
                            }
                            let _ =
                                sender_aplicar
                                    .input_sender()
                                    .send(Mensagem::LegendasAplicadas {
                                        geracao,
                                        rotulo,
                                        resultado,
                                    });
                        });
                    }
                    Err(erro) => self.mostrar_erro("Falha ao carregar legendas", &erro),
                }
            }
            Mensagem::LegendasAplicadas {
                geracao,
                rotulo,
                resultado,
            } => {
                if geracao != self.geracao_legendas {
                    return;
                }
                match resultado {
                    Ok(()) => self.mostrar_toast(&format!("Legendas: {rotulo}.")),
                    Err(erro) => self.mostrar_erro("Falha ao aplicar legendas", &erro),
                }
            }
            Mensagem::AlternarTelaCheia => {
                self.alternar_tela_cheia();
            }
            Mensagem::AtualizarTelaCheia => {
                self.atualizar_tela_cheia(&sender);
            }
            Mensagem::AjustarVideo => {
                if let Some(video) = &self.video_embutido {
                    if self.revelador_video.reveals_child() {
                        video.ajustar(&self.janela, &self.area_video);
                    }
                }
            }
            Mensagem::RolagemComentarios(valor) => {
                self.ajustar_video_por_rolagem(valor, &sender);
            }
            Mensagem::AlternarVideo => {
                let recolhido = !self.video_recolhido.get();
                self.definir_video_recolhido(recolhido, &sender);
            }
            Mensagem::MostrarVideo => {
                if let Some(video) = &self.video_embutido {
                    if self.revelador_video.reveals_child() && !self.video_ocioso.get() {
                        video.ajustar(&self.janela, &self.area_video);
                        video.mostrar();
                    }
                }
            }
            Mensagem::AlternarMudo => {
                let novo = if self.volume_atual > 0.5 {
                    self.volume_antes_mudo = self.volume_atual;
                    0.0
                } else {
                    if self.volume_antes_mudo <= 0.5 {
                        self.volume_antes_mudo = 100.0;
                    }
                    self.volume_antes_mudo
                };
                self.volume_atual = novo;
                self.barra.volume.set_value(novo);
                self.executar_controle(
                    &sender,
                    move || player::definir_volume(novo.round() as u32),
                );
            }
            Mensagem::AjustarVolume(delta) => {
                let novo = (self.volume_atual + delta).clamp(0.0, 130.0);
                self.volume_atual = novo;
                self.barra.volume.set_value(novo);
                self.executar_controle(
                    &sender,
                    move || player::definir_volume(novo.round() as u32),
                );
            }
            Mensagem::Mover(segundos) => {
                self.executar_controle(&sender, move || player::mover(segundos));
            }
            Mensagem::BuscarRelativo(segundos) => {
                self.executar_controle(&sender, move || player::buscar_relativo(segundos));
            }
            Mensagem::PularAtras => {
                if self.ultimo_pulo_em.elapsed() < std::time::Duration::from_millis(180) {
                    return;
                }
                self.ultimo_pulo_em = std::time::Instant::now();
                let pulo = -(self.pulo_segundos as f64);
                self.executar_controle(&sender, move || player::buscar_relativo(pulo));
            }
            Mensagem::PularFrente => {
                if self.ultimo_pulo_em.elapsed() < std::time::Duration::from_millis(180) {
                    return;
                }
                self.ultimo_pulo_em = std::time::Instant::now();
                let pulo = self.pulo_segundos as f64;
                self.executar_controle(&sender, move || player::buscar_relativo(pulo));
            }
            Mensagem::DefinirPuloSegundos(segundos) => {
                self.pulo_segundos = match segundos {
                    10 => 10,
                    15 => 15,
                    30 => 30,
                    _ => 5,
                };
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Pulo: {} s", self.pulo_segundos));
            }
            Mensagem::IrPara(segundos) => {
                self.barra.ajustando.set(false);
                self.executar_controle(&sender, move || player::ir_para(segundos));
            }
            Mensagem::Volume(valor) => {
                let valor = valor.clamp(0.0, 130.0);
                self.volume_atual = valor;
                self.salvar_preferencias();
                let valor_u = valor.round() as u32;
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_volume(valor_u));
                }
            }
            Mensagem::RecomecarVideo => {
                if let Some(id) = self.video_hist_id.clone() {
                    let _ = biblioteca::limpar_posicao_video(&id);
                }
                self.posicao_atual = None;
                self.ultima_gravacao_posicao = std::time::Instant::now();
                self.barra.ajustando.set(false);
                self.executar_controle(&sender, || player::ir_para(0.0));
                self.mostrar_toast("Começando do início.");
            }
            Mensagem::Parar => {
                self.salvar_posicao_atual();
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = player::parar();
                    let _ = sender.input_sender().send(Mensagem::Parada(resultado));
                });
            }
            Mensagem::Controle(resultado) => {
                if let Err(erro) = resultado {
                    self.mostrar_erro("Falha no player", &erro);
                }
            }
            Mensagem::Parada(resultado) => match resultado {
                Ok(()) => {
                    self.video_hist_id = None;
                    self.video_atual_resumo = None;
                    self.posicao_atual = None;
                    self.barra.ajustando.set(false);
                    self.barra.revelador.set_reveal_child(false);
                    self.revelador_video.set_reveal_child(false);
                    if let Some(video) = &self.video_embutido {
                        video.ocultar();
                    }
                    self.limpar_estado_legendas();
                    self.sair_modo_player(&sender);
                    self.mostrar_toast("Reprodução parada.");
                }
                Err(erro) => self.mostrar_erro("Falha ao parar", &erro),
            },
            Mensagem::Evento(evento) => match evento {
                EventoPlayer::Estado(estado) => {
                    self.aplicar_estado(&estado);
                    self.verificar_sponsorblock(&estado, &sender);
                }
                EventoPlayer::Fim => {
                    if let Some(id) = self.video_hist_id.take() {
                        let _ = biblioteca::limpar_posicao_video(&id);
                    }
                    self.video_atual_resumo = None;
                    self.posicao_atual = None;
                    self.barra
                        .icone_pausa
                        .set_icon_name(Some("media-playback-start-symbolic"));

                    let proximo = if self.autoplay_ativo {
                        self.retirar_proximo_da_fila()
                    } else {
                        None
                    };

                    if let Some(proximo) = proximo {
                        enviar(
                            &sender,
                            Mensagem::AbrirVideo {
                                url: proximo.url,
                                titulo: proximo.titulo,
                                canal: proximo.canal,
                            },
                        );
                    } else {
                        // Sem próximo vídeo: esconde o embed para não deixar
                        // a janela do mpv vazia e transparente sobre o desktop.
                        self.revelador_video.set_reveal_child(false);
                        if let Some(video) = &self.video_embutido {
                            video.ocultar();
                        }
                        self.barra.revelador.set_reveal_child(false);
                        self.limpar_estado_legendas();
                        self.sair_modo_player(&sender);
                        self.mostrar_toast("Vídeo concluído.");
                    }
                }
                EventoPlayer::Falha(motivo) => {
                    let inicio = self.posicao_atual.map(|(segundos, _)| segundos as f64);
                    let pode_retry = self.tentativas_reproducao == 0
                        && inicio.unwrap_or(0.0) < 30.0
                        && ytdlp::falha_transitoria_inicio(&motivo);
                    if pode_retry {
                        if let (Some(url), Some(video)) =
                            (self.url_atual.clone(), self.video_atual_resumo.clone())
                        {
                            eprintln!(
                                "Falha transitória na reprodução; tentando novamente (1/1): {motivo}"
                            );
                            enviar(
                                &sender,
                                Mensagem::IniciarVideo {
                                    url,
                                    titulo: video.titulo,
                                    canal: video.canal,
                                    inicio,
                                    tentativa: self.tentativas_reproducao + 1,
                                },
                            );
                            return;
                        }
                    }
                    let dica = ytdlp::dica_para_texto(&motivo)
                        .unwrap_or("Veja ~/.cache/rusttube/mpv.log para detalhes.");
                    self.atualizar_estado(&format!("Falha na reprodução: {motivo}. {dica}"), true);
                    eprintln!("Falha na reprodução: {motivo}");
                }
            },
            Mensagem::SponsorBlock {
                video_id,
                segmentos,
            } => {
                if self.video_atual.as_deref() == Some(video_id.as_str()) {
                    let total = segmentos.len();
                    self.segmentos = segmentos;
                    if total > 0 {
                        let estado = if self.sponsorblock_ativo {
                            "ativo"
                        } else {
                            "desativado"
                        };
                        self.atualizar_estado(
                            &format!("SponsorBlock: {total} trecho(s) encontrado(s) ({estado})."),
                            false,
                        );
                    }
                }
            }
            Mensagem::AlternarSponsorBlock => {
                self.sponsorblock_ativo = !self.sponsorblock_ativo;
                let texto = if self.sponsorblock_ativo {
                    "SponsorBlock ativado."
                } else {
                    "SponsorBlock desativado."
                };
                self.salvar_preferencias();
                self.mostrar_toast(texto);
            }
            Mensagem::MostrarFila => self.mostrar_fila(&sender),
            Mensagem::AdicionarFila(video) => self.adicionar_a_fila(*video, &sender),
            Mensagem::EnfileirarAtual => {
                if let Some(video) = self.video_atual_resumo.clone() {
                    self.adicionar_a_fila(video, &sender);
                } else {
                    self.mostrar_toast("Nenhum vídeo em reprodução para enfileirar.");
                }
            }
            Mensagem::RemoverFila(id) => {
                if biblioteca::fila_remover(&mut self.fila_manual, &id) {
                    self.salvar_fila_manual();
                    self.mostrar_toast("Removido de Assistir depois.");
                    if self.modo_fila {
                        self.renderizar_fila(&sender);
                    }
                }
            }
            Mensagem::MoverFila { id, para_cima } => {
                if biblioteca::fila_mover(&mut self.fila_manual, &id, para_cima) {
                    self.salvar_fila_manual();
                    if self.modo_fila {
                        self.renderizar_fila(&sender);
                    }
                }
            }
            Mensagem::LimparFila => {
                if !self.fila_manual.is_empty() {
                    self.fila_manual.clear();
                    self.salvar_fila_manual();
                    self.mostrar_toast("Fila limpa.");
                    if self.modo_fila {
                        self.renderizar_fila(&sender);
                    }
                }
            }
            Mensagem::MostrarHistorico => {
                self.salvar_posicao_atual();
                self.ocultar_cabecalho_canal();
                self.geracao += 1;
                self.cabecalho = "Histórico".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.definir_nav_ativo(Some("historico"));
                let videos = biblioteca::carregar_historico();
                self.exibir_resultados(videos, None, false, &sender);
                self.historico_barra.set_visible(true);
                let filtro = self.historico_busca.text().to_string();
                self.filtrar_historico(&filtro);
            }
            Mensagem::FiltrarHistorico(termo) => self.filtrar_historico(&termo),
            Mensagem::RemoverDoHistorico(id) => match biblioteca::remover_historico(&id) {
                Ok(true) => {
                    self.geracao += 1;
                    self.cabecalho = "Histórico".to_string();
                    let videos = biblioteca::carregar_historico();
                    self.exibir_resultados(videos, None, false, &sender);
                    self.historico_barra.set_visible(true);
                    let filtro = self.historico_busca.text().to_string();
                    self.filtrar_historico(&filtro);
                    self.mostrar_toast("Vídeo removido do histórico.");
                }
                Ok(false) => {}
                Err(erro) => self.mostrar_erro("Falha ao remover do histórico", &erro),
            },
            Mensagem::LimparHistorico => {
                if let Err(erro) = biblioteca::limpar_historico() {
                    self.mostrar_erro("Falha ao limpar o histórico", &erro);
                    return;
                }
                self.geracao += 1;
                self.cabecalho = "Histórico".to_string();
                self.historico_busca.set_text("");
                self.exibir_resultados(Vec::new(), None, false, &sender);
                self.historico_barra.set_visible(true);
                self.mostrar_toast("Histórico limpo.");
            }
            Mensagem::MostrarInscricoes => self.carregar_inscricoes(&sender),
            Mensagem::MostrarVideosInscricoes => {
                self.ocultar_cabecalho_canal();
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = "Vídeos recentes das inscrições".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.definir_nav_ativo(Some("inscricoes"));
                self.limpar_grade();
                self.videos.clear();
                self.modo_playlists_canal = false;
                self.atualizar_estado("Carregando vídeos recentes das inscrições…", false);
                let sender_recentes = sender.clone();
                thread::spawn(move || {
                    let resultado = biblioteca::videos_de_inscricoes().map(|v| (v, None));
                    let miniaturas = resultado.as_ref().ok().map(|(videos, _)| videos.clone());
                    enviar(
                        &sender_recentes,
                        Mensagem::Resultados {
                            geracao,
                            videos: resultado,
                            anexar: false,
                        },
                    );
                    if let Some(videos) = miniaturas {
                        fonte::preparar_miniaturas(&videos);
                        let _ = sender_recentes
                            .input_sender()
                            .send(Mensagem::MiniaturasProntas { geracao });
                    }
                });
            }
            Mensagem::MostrarFeedInscricao {
                nome,
                feed,
                canal_id,
            } => {
                self.ocultar_cabecalho_canal();
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = format!("Inscrição: {nome}");
                self.canal_atual = Some(canal_id);
                self.modo_playlists_canal = false;
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.definir_nav_ativo(Some("inscricoes"));
                self.limpar_grade();
                self.videos.clear();
                self.atualizar_estado("Carregando vídeos do canal (RSS)…", false);
                let sender_feed = sender.clone();
                thread::spawn(move || {
                    let resultado = biblioteca::videos_de_feed(&feed).map(|v| (v, None));
                    enviar(
                        &sender_feed,
                        Mensagem::Resultados {
                            geracao,
                            videos: resultado,
                            anexar: false,
                        },
                    );
                });
            }
            Mensagem::GerenciarInscricoes => {
                super::dialogos::mostrar_gerenciar_inscricoes(&self.janela, &sender);
            }
            Mensagem::AbrirConfiguracoes => {
                super::dialogos::mostrar_configuracoes(
                    &self.janela,
                    &sender,
                    &self.regiao,
                    &self.idioma,
                );
            }
            Mensagem::DefinirRegiaoIdioma { regiao, idioma } => {
                let mudou = self.regiao != regiao || self.idioma != idioma;
                self.regiao = regiao;
                self.idioma = idioma;
                self.salvar_preferencias();
                self.mostrar_toast(&format!(
                    "Região: {} · Idioma: {}",
                    self.regiao, self.idioma
                ));
                if mudou {
                    if matches!(self.consulta, Consulta::Tendencias) {
                        self.carregar_tendencias(&sender);
                    } else if let Consulta::Busca(t) = self.consulta.clone() {
                        self.carregar_busca(t, &sender);
                    }
                }
            }
            Mensagem::InscricoesAlteradas => {
                if self.cabecalho == "Inscrições" {
                    self.carregar_inscricoes(&sender);
                }
            }
            Mensagem::AbrirCanal(canal_id) => {
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = "Canal".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.definir_nav_ativo(None);
                self.limpar_grade();
                self.videos.clear();
                self.cabecalho_canal.set_visible(false);
                self.atualizar_estado("Carregando canal…", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado =
                        (|| {
                            let canais = youtube::canais_por_ids(std::slice::from_ref(&canal_id))?;
                            let canal = canais.into_iter().next().ok_or_else(|| {
                                Erro::RespostaInvalida {
                                    programa: "API do YouTube".to_string(),
                                    motivo: "canal não encontrado".to_string(),
                                }
                            })?;
                            let uploads = canal.uploads_playlist.clone().ok_or_else(|| {
                                Erro::RespostaInvalida {
                                    programa: "API do YouTube".to_string(),
                                    motivo: "canal sem playlist de uploads".to_string(),
                                }
                            })?;
                            let pagina = youtube::itens_playlist_pagina(
                                &uploads,
                                fonte::LIMITE_INTERFACE,
                                None,
                            )?;
                            Ok::<_, Erro>((canal, uploads, pagina))
                        })();
                    match resultado {
                        Ok((canal, uploads, pagina)) => {
                            enviar(&sender, Mensagem::CabecalhoCanal(canal.clone()));
                            enviar(
                                &sender,
                                Mensagem::TituloCabecalho {
                                    geracao,
                                    texto: format!("Canal: {}", canal.titulo),
                                },
                            );
                            // Configura consulta para paginação dos uploads.
                            let _ = sender.input_sender().send(Mensagem::CanalUploadsProntos {
                                geracao,
                                canal_id: canal.id.clone(),
                                uploads_playlist: uploads,
                                videos: pagina.videos,
                                proxima_pagina: pagina.proxima_pagina,
                            });
                        }
                        Err(erro) => {
                            enviar(
                                &sender,
                                Mensagem::Resultados {
                                    geracao,
                                    videos: Err(erro),
                                    anexar: false,
                                },
                            );
                        }
                    }
                });
            }
            Mensagem::CabecalhoCanal(canal) => {
                self.canal_atual = Some(canal.id.clone());
                self.canal_atual_uploads = canal.uploads_playlist.clone();
                let inscrito = biblioteca::esta_inscrito(&canal.id);
                self.botao_inscrever_canal.set_label(if inscrito {
                    "Inscrito (remover)"
                } else {
                    "Inscrever"
                });
                let inicial = canal
                    .titulo
                    .trim()
                    .chars()
                    .next()
                    .map(|c| c.to_uppercase().collect::<String>())
                    .unwrap_or_else(|| "?".to_string());
                self.canal_avatar.set_text(&inicial);
                self.canal_avatar.set_visible(true);
                self.canal_avatar_imagem.set_visible(false);
                self.canal_titulo.set_text(&canal.titulo);
                self.canal_detalhe
                    .set_text(&formato::inscritos(canal.inscritos));
                let descricao = canal
                    .descricao
                    .as_deref()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .unwrap_or("Sem descrição pública.");
                self.canal_descricao.set_text(descricao);
                self.cabecalho_canal.set_visible(true);

                if let Some(url) = canal.miniatura.clone() {
                    let id = canal.id.clone();
                    let sender_avatar = sender.clone();
                    thread::spawn(move || {
                        if let Some(caminho) = youtube::baixar_imagem_cache(&url, &id, false) {
                            let _ =
                                sender_avatar
                                    .input_sender()
                                    .send(Mensagem::AvatarCanalCarregado {
                                        canal_id: id,
                                        caminho,
                                    });
                        }
                    });
                }
            }
            Mensagem::AvatarCanalCarregado { canal_id, caminho } => {
                if self.canal_atual.as_deref() != Some(canal_id.as_str()) {
                    return;
                }
                self.canal_avatar_imagem.set_filename(Some(&caminho));
                self.canal_avatar_imagem.set_visible(true);
                self.canal_avatar.set_visible(false);
            }
            Mensagem::CanalUploadsProntos {
                geracao,
                canal_id,
                uploads_playlist,
                videos,
                proxima_pagina,
            } => {
                if geracao != self.geracao {
                    return;
                }
                self.canal_atual = Some(canal_id.clone());
                self.canal_atual_uploads = Some(uploads_playlist.clone());
                let inscrito = biblioteca::esta_inscrito(&canal_id);
                self.botao_inscrever_canal.set_label(if inscrito {
                    "Inscrito (remover)"
                } else {
                    "Inscrever"
                });
                self.consulta = Consulta::CanalUploads(uploads_playlist);
                self.exibir_resultados(videos, proxima_pagina, false, &sender);
            }
            Mensagem::AbrirPlaylist(lista) => {
                self.abrir_playlist(lista, &sender);
            }
            Mensagem::MostrarUploadsCanal => {
                let Some(uploads) = self.canal_atual_uploads.clone() else {
                    return;
                };
                self.modo_playlists_canal = false;
                self.consulta = Consulta::CanalUploads(uploads);
                self.carregar_consulta(false, &sender);
            }
            Mensagem::MostrarPopularesCanal => {
                let Some(canal_id) = self.canal_atual.clone() else {
                    return;
                };
                if !youtube::configurada() {
                    self.mostrar_toast("A API do YouTube não está configurada.");
                    return;
                }
                self.modo_playlists_canal = false;
                self.consulta = Consulta::CanalPopulares(canal_id);
                self.carregar_consulta(false, &sender);
            }
            Mensagem::InscreverCanalAtual => {
                let Some(canal_id) = self.canal_atual.clone() else {
                    self.mostrar_toast("Nenhum canal selecionado.");
                    return;
                };
                if biblioteca::esta_inscrito(&canal_id) {
                    match biblioteca::remover_inscricao(&canal_id) {
                        Ok(()) => {
                            self.botao_inscrever_canal.set_label("Inscrever");
                            self.mostrar_toast("Inscrição removida.");
                            let _ = sender.input_sender().send(Mensagem::InscricoesAlteradas);
                        }
                        Err(e) => self.mostrar_erro("Falha ao remover inscrição", &e),
                    }
                } else {
                    let nome = self.canal_titulo.text().to_string();
                    match biblioteca::adicionar_inscricao_canal(&canal_id, &nome, None) {
                        Ok(_) => {
                            self.botao_inscrever_canal.set_label("Inscrito (remover)");
                            self.mostrar_toast("Canal inscrito.");
                            let _ = sender.input_sender().send(Mensagem::InscricoesAlteradas);
                        }
                        Err(e) => self.mostrar_erro("Falha ao inscrever", &e),
                    }
                }
            }
            Mensagem::MostrarPlaylistsCanal => {
                let Some(canal_id) = self.canal_atual.clone() else {
                    return;
                };
                self.geracao += 1;
                let geracao = self.geracao;
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.limpar_grade();
                self.videos.clear();
                self.modo_playlists_canal = true;
                self.modo_inscricoes = false;
                self.atualizar_estado("Carregando playlists do canal…", false);
                let sender_pl = sender.clone();
                thread::spawn(move || {
                    let playlists = youtube::playlists_do_canal_pagina(&canal_id, 25, None)
                        .map_err(|e| e.to_string());
                    let _ = sender_pl
                        .input_sender()
                        .send(Mensagem::PlaylistsCanalCarregadas {
                            geracao,
                            canal_id,
                            playlists,
                            anexar: false,
                        });
                });
            }
            Mensagem::MostrarSecoesCanal => {
                let Some(canal_id) = self.canal_atual.clone() else {
                    return;
                };
                if !youtube::configurada() {
                    self.mostrar_toast("A API do YouTube não está configurada.");
                    return;
                }
                self.geracao += 1;
                let geracao = self.geracao;
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.limpar_grade();
                self.videos.clear();
                self.modo_playlists_canal = false;
                self.modo_inscricoes = true;
                self.atualizar_estado("Carregando seções do canal…", false);
                let sender_secoes = sender.clone();
                thread::spawn(move || {
                    let secoes = youtube::secoes_canal(&canal_id).map_err(|e| e.to_string());
                    let _ = sender_secoes
                        .input_sender()
                        .send(Mensagem::SecoesCanalCarregadas { geracao, secoes });
                });
            }
            Mensagem::SecoesCanalCarregadas { geracao, secoes } => {
                self.liberar_carregamento(geracao);
                if geracao != self.geracao {
                    return;
                }
                match secoes {
                    Ok(secoes) => {
                        self.limpar_grade();
                        if secoes.is_empty() {
                            self.atualizar_estado("Este canal não tem seções públicas.", false);
                            return;
                        }
                        self.atualizar_estado(&format!("{} seções do canal.", secoes.len()), false);
                        for (i, secao) in secoes.iter().enumerate() {
                            let titulo = secao
                                .titulo
                                .clone()
                                .unwrap_or_else(|| "(sem título)".to_string());
                            let texto = format!("{titulo} — {}", secao.tipo);
                            let rotulo = gtk::Label::new(Some(&texto));
                            rotulo.set_xalign(0.0);
                            rotulo.set_wrap(true);
                            rotulo.add_css_class("secao-canal");
                            let linha = (i / self.colunas.max(1)) as i32;
                            let coluna = (i % self.colunas.max(1)) as i32;
                            self.grade.attach(&rotulo, coluna, linha, 1, 1);
                        }
                    }
                    Err(erro) => {
                        self.atualizar_estado(&format!("Falha ao carregar seções: {erro}"), true);
                    }
                }
            }
            Mensagem::ResultadosPlaylistsBusca {
                geracao,
                playlists,
                proxima_pagina,
                anexar,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.geracao {
                    return;
                }
                if !anexar {
                    self.limpar_grade();
                    self.videos.clear();
                    self.modo_playlists_canal = false;
                    self.modo_inscricoes = false;
                }
                self.proxima_pagina = proxima_pagina;
                self.botao_mais.set_visible(self.proxima_pagina.is_some());
                if playlists.is_empty() && !anexar {
                    self.atualizar_estado("Nenhuma playlist encontrada.", false);
                    return;
                }
                let inicio = self.cartoes.len();
                self.atualizar_estado(
                    &format!("{} playlists encontradas.", inicio + playlists.len()),
                    false,
                );
                for (i, pl) in playlists.iter().enumerate() {
                    let indice = inicio + i;
                    let cartao = super::cartoes::montar_cartao_playlist(pl, &sender);
                    let colunas = self.colunas.max(1);
                    let linha = (indice / colunas) as i32;
                    let coluna = (indice % colunas) as i32;
                    self.grade.attach(&cartao, coluna, linha, 1, 1);
                    self.cartoes.push(cartao);
                }
            }
            Mensagem::ResultadosCanais {
                geracao,
                canais,
                proxima_pagina,
                anexar,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.geracao {
                    return;
                }
                if !anexar {
                    self.limpar_grade();
                    self.videos.clear();
                    self.modo_playlists_canal = false;
                    self.modo_inscricoes = false;
                }
                self.proxima_pagina = proxima_pagina;
                self.botao_mais.set_visible(self.proxima_pagina.is_some());
                if canais.is_empty() && !anexar {
                    self.atualizar_estado("Nenhum canal encontrado.", false);
                    return;
                }
                let inicio = self.cartoes.len();
                self.atualizar_estado(
                    &format!("{} canais encontrados.", inicio + canais.len()),
                    false,
                );
                for (i, canal) in canais.iter().enumerate() {
                    let indice = inicio + i;
                    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                    caixa.add_css_class("cartao-canal");
                    caixa.set_margin_top(6);
                    caixa.set_margin_bottom(6);
                    caixa.set_margin_start(6);
                    caixa.set_margin_end(6);
                    let avatar = gtk::Label::new(Some("👤"));
                    avatar.add_css_class("avatar-canal");
                    caixa.append(&avatar);
                    let textos = gtk::Box::new(gtk::Orientation::Vertical, 4);
                    let nome = gtk::Label::new(Some(&canal.titulo));
                    nome.set_xalign(0.0);
                    nome.add_css_class("titulo-canal");
                    textos.append(&nome);
                    if let Some(desc) = &canal.descricao {
                        let desc = desc.trim();
                        if !desc.is_empty() {
                            let label = gtk::Label::new(Some(desc));
                            label.set_xalign(0.0);
                            label.set_wrap(true);
                            label.set_lines(2);
                            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                            label.add_css_class("detalhe-canal");
                            textos.append(&label);
                        }
                    }
                    let botao = gtk::Button::with_label("Abrir canal");
                    botao.add_css_class("flat");
                    let sender_canal = sender.clone();
                    let id = canal.id.clone();
                    botao.connect_clicked(move |_| {
                        let _ = sender_canal
                            .input_sender()
                            .send(Mensagem::AbrirCanal(id.clone()));
                    });
                    textos.append(&botao);
                    caixa.append(&textos);
                    let colunas = self.colunas.max(1);
                    let linha = (indice / colunas) as i32;
                    let coluna = (indice % colunas) as i32;
                    self.grade.attach(&caixa, coluna, linha, 1, 1);
                    self.cartoes.push(caixa);
                }
            }
            Mensagem::PlaylistsCanalCarregadas {
                geracao,
                canal_id,
                playlists,
                anexar,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.geracao {
                    return;
                }
                let _ = canal_id;
                match playlists {
                    Ok((listas, proxima)) => {
                        if !anexar {
                            self.limpar_grade();
                            self.videos.clear();
                        }
                        self.modo_playlists_canal = true;
                        self.proxima_pagina = proxima;
                        self.botao_mais.set_visible(self.proxima_pagina.is_some());
                        if listas.is_empty() && !anexar {
                            self.atualizar_estado("Este canal não tem playlists públicas.", false);
                            return;
                        }
                        let inicio = self.cartoes.len();
                        self.atualizar_estado(
                            &format!("{} playlists carregadas.", inicio + listas.len()),
                            false,
                        );
                        for (i, pl) in listas.iter().enumerate() {
                            let indice = inicio + i;
                            let cartao = super::cartoes::montar_cartao_playlist(pl, &sender);
                            let colunas = self.colunas.max(1);
                            self.grade.attach(
                                &cartao,
                                (indice % colunas) as i32,
                                (indice / colunas) as i32,
                                1,
                                1,
                            );
                            self.cartoes.push(cartao);
                        }
                        self.ajustar_altura_miniaturas(self.grade.width(), None);
                    }
                    Err(erro) => self.atualizar_estado(
                        &format!("Não foi possível carregar playlists: {erro}"),
                        true,
                    ),
                }
            }
            Mensagem::TituloCabecalho { geracao, texto } => {
                if geracao == self.geracao {
                    self.cabecalho = texto;
                    self.atualizar_titulo_lateral();
                }
            }
            Mensagem::DefinirQualidade(valor) => {
                let qualidade = normalizar_qualidade(&valor);
                if self.qualidade != qualidade {
                    self.qualidade = qualidade.to_string();
                    self.salvar_preferencias();
                }
                self.atualizar_estado(
                    &format!(
                        "Qualidade: {} (aplicada ao próximo vídeo).",
                        rotulo_qualidade(qualidade)
                    ),
                    false,
                );
            }
            Mensagem::DefinirVelocidade(velocidade) => {
                let velocidade = velocidade.clamp(0.25, 3.0);
                self.velocidade = velocidade;
                self.salvar_preferencias();
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_velocidade(velocidade));
                }
                self.atualizar_estado(
                    &format!("Velocidade: {}.", rotulo_velocidade(velocidade)),
                    false,
                );
            }
            Mensagem::AlternarRepeticao(ativa) => {
                self.repetir = ativa;
                self.salvar_preferencias();
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_repeticao(ativa));
                }
                self.atualizar_estado(
                    if ativa {
                        "Repetição ativada."
                    } else {
                        "Repetição desativada."
                    },
                    false,
                );
            }
            Mensagem::DefinirFiltroOrdem(v) => {
                self.ordem_busca = v;
                self.salvar_preferencias();
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroDuracao(v) => {
                self.duracao_busca = v;
                self.salvar_preferencias();
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroAoVivo(v) => {
                self.ao_vivo_busca = v;
                self.salvar_preferencias();
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroDefinicao(v) => {
                self.definicao_busca = v;
                self.salvar_preferencias();
                self.recarregar_busca_atual(&sender);
            }
            Mensagem::DefinirFiltroLegenda(v) => {
                self.legenda_busca = v;
                self.salvar_preferencias();
                self.recarregar_busca_atual(&sender);
            }
            Mensagem::DefinirFiltroIncorporavel(v) => {
                self.incorporavel_busca = v;
                self.salvar_preferencias();
                self.recarregar_busca_atual(&sender);
            }
            Mensagem::DefinirFiltroTipo(v) => {
                self.tipo_busca = v;
                self.recarregar_busca_atual(&sender);
            }
            Mensagem::DefinirFiltroPeriodo(v) => {
                self.periodo_busca = v;
                self.salvar_preferencias();
                self.recarregar_busca_atual(&sender);
            }
            Mensagem::Aviso(texto) => {
                self.mostrar_toast(&texto);
            }
            Mensagem::DefinirCategoriaIndice(indice) => {
                let categoria = if indice == 0 {
                    None
                } else {
                    self.categorias_ids.get((indice - 1) as usize).cloned()
                };
                if self.categoria != categoria {
                    self.categoria = categoria;
                    match self.consulta.clone() {
                        Consulta::Tendencias => self.carregar_tendencias(&sender),
                        Consulta::Busca(t)
                        | Consulta::BuscaCanais(t)
                        | Consulta::BuscaPlaylists(t) => self.carregar_busca(t, &sender),
                        Consulta::CanalUploads(_)
                        | Consulta::CanalPopulares(_)
                        | Consulta::Playlist(_) => {}
                    }
                }
            }
            Mensagem::CategoriasCarregadas(categorias) => {
                let mut nomes: Vec<String> = Vec::with_capacity(categorias.len() + 1);
                nomes.push("Todas as categorias".to_string());
                let mut ids = Vec::with_capacity(categorias.len());
                for c in categorias {
                    nomes.push(c.titulo);
                    ids.push(c.id);
                }
                let refs: Vec<&str> = nomes.iter().map(String::as_str).collect();
                let modelo = gtk::StringList::new(&refs);
                self.categorias_dropdown.set_model(Some(&modelo));
                self.categorias_dropdown.set_selected(0);
                self.categorias_ids = ids;
                self.categoria = None;
            }
            Mensagem::TocarFila => {
                if let Some(proximo) = self.retirar_proximo_da_fila() {
                    enviar(
                        &sender,
                        Mensagem::AbrirVideo {
                            url: proximo.url,
                            titulo: proximo.titulo,
                            canal: proximo.canal,
                        },
                    );
                } else {
                    self.atualizar_estado("Fila vazia.", false);
                    self.mostrar_toast("A fila está vazia.");
                }
            }
            Mensagem::DetalhesVideoCarregados { id, video } => {
                if self.video_atual.as_deref() != Some(id.as_str()) {
                    return;
                }
                if let Some(video) = *video {
                    self.aplicar_detalhes_video(&video);
                }
            }
            Mensagem::ComentariosCarregados {
                id,
                comentarios,
                anexar,
            } => {
                if self.video_atual.as_deref() != Some(id.as_str()) {
                    return;
                }
                self.botao_mais_comentarios.set_sensitive(true);
                match comentarios {
                    Ok(pagina) => {
                        self.mostrar_comentarios(&pagina.comentarios, anexar, &sender);
                        self.comentarios_proxima_pagina = pagina.proxima_pagina;
                        self.botao_mais_comentarios
                            .set_visible(self.comentarios_proxima_pagina.is_some());
                        if anexar && self.comentarios_proxima_pagina.is_none() {
                            self.comentarios_status.set_visible(false);
                        }
                    }
                    Err(erro) => {
                        if !anexar {
                            self.limpar_comentarios();
                        }
                        self.comentarios_status
                            .set_text(&format!("Não foi possível carregar comentários: {erro}"));
                        self.comentarios_status.set_visible(true);
                        self.botao_mais_comentarios.set_visible(false);
                    }
                }
            }
            Mensagem::CarregarMaisComentarios => {
                let Some(id) = self.video_atual.clone() else {
                    return;
                };
                let Some(pagina) = self.comentarios_proxima_pagina.clone() else {
                    return;
                };
                self.botao_mais_comentarios.set_sensitive(false);
                self.comentarios_status
                    .set_text("Carregando mais comentários…");
                self.comentarios_status.set_visible(true);
                let sender_com = sender.clone();
                let ordem = self.comentarios_ordem.clone();
                std::thread::spawn(move || {
                    let comentarios =
                        youtube::listar_comentarios_publicos(&id, 20, Some(&pagina), &ordem)
                            .map_err(|e| e.to_string());
                    let _ = sender_com
                        .input_sender()
                        .send(Mensagem::ComentariosCarregados {
                            id,
                            comentarios,
                            anexar: true,
                        });
                });
            }
            Mensagem::DefinirOrdemComentarios(ordem) => {
                if self.comentarios_ordem == ordem {
                    return;
                }
                self.comentarios_ordem = ordem;
                let Some(id) = self.video_atual.clone() else {
                    return;
                };
                self.comentarios_proxima_pagina = None;
                self.botao_mais_comentarios.set_visible(false);
                self.botao_mais_comentarios.set_sensitive(true);
                self.limpar_comentarios();
                self.comentarios_status.set_text("Carregando comentários…");
                self.comentarios_status.set_visible(true);
                let sender_com = sender.clone();
                let ordem = self.comentarios_ordem.clone();
                std::thread::spawn(move || {
                    let comentarios = youtube::listar_comentarios_publicos(&id, 20, None, &ordem)
                        .map_err(|e| e.to_string());
                    let _ = sender_com
                        .input_sender()
                        .send(Mensagem::ComentariosCarregados {
                            id,
                            comentarios,
                            anexar: false,
                        });
                });
            }
            Mensagem::CarregarRespostasComentario(id_comentario) => {
                let Some((_, botao)) = self.caixas_respostas.get(&id_comentario) else {
                    return;
                };
                botao.set_sensitive(false);
                botao.set_label("Carregando respostas…");
                let pagina = self.proximas_paginas_respostas.get(&id_comentario).cloned();
                let anexar = pagina.is_some();
                let sender_res = sender.clone();
                std::thread::spawn(move || {
                    let respostas =
                        youtube::listar_respostas_comentario(&id_comentario, 20, pagina.as_deref())
                            .map_err(|e| e.to_string());
                    let _ =
                        sender_res
                            .input_sender()
                            .send(Mensagem::RespostasComentarioCarregadas {
                                id_comentario,
                                respostas,
                                anexar,
                            });
                });
            }
            Mensagem::RespostasComentarioCarregadas {
                id_comentario,
                respostas,
                anexar,
            } => {
                let Some((caixa, botao)) = self.caixas_respostas.get(&id_comentario).cloned()
                else {
                    return;
                };
                match respostas {
                    Ok(pagina) => {
                        for resposta in &pagina.comentarios {
                            caixa.append(
                                &super::resultados::montar_card_comentario(
                                    resposta, false, &sender,
                                )
                                .0,
                            );
                        }
                        if let Some(proxima) = pagina.proxima_pagina {
                            self.proximas_paginas_respostas
                                .insert(id_comentario, proxima);
                            botao.set_label("Carregar mais respostas");
                            botao.set_sensitive(true);
                            botao.set_visible(true);
                        } else {
                            self.proximas_paginas_respostas.remove(&id_comentario);
                            if pagina.comentarios.is_empty() && !anexar {
                                botao.set_label("Sem respostas");
                                botao.set_sensitive(false);
                            } else {
                                botao.set_visible(false);
                            }
                        }
                    }
                    Err(_) => {
                        botao.set_label("Falha ao carregar respostas");
                        botao.set_sensitive(true);
                    }
                }
            }
            Mensagem::AlternarDescricao => {
                self.alternar_descricao();
            }
            Mensagem::AbrirCanalAtual => {
                if let Some(canal_id) = self.canal_atual.clone() {
                    let _ = sender.input_sender().send(Mensagem::AbrirCanal(canal_id));
                } else {
                    self.atualizar_estado("Canal do vídeo atual indisponível.", false);
                }
            }
            Mensagem::VoltarLista => {
                let pos = self.posicao_rolagem;
                let rolagem = self.rolagem.clone();
                gtk::glib::idle_add_local_once(move || {
                    rolagem.vadjustment().set_value(pos);
                });
            }
            Mensagem::BuscarAtualizacao => {
                super::dialogos::mostrar_como_atualizar(&self.janela);
            }
            Mensagem::MostrarUsoApi => {
                super::dialogos::mostrar_uso_api(&self.janela);
            }
            Mensagem::MostrarDiagnostico => {
                super::dialogos::mostrar_diagnostico(&self.janela);
            }
        }
    }
}

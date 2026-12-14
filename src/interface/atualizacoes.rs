// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl JanelaPrincipal {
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
                self.sugestoes_popover.popdown();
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
            Mensagem::ContaEntrar => {
                use crate::youtube_account::{ContaYoutube, ESCOPO_GERENCIAMENTO, ESCOPO_LEITURA};
                let conta = ContaYoutube::novo();
                let escopos = vec![ESCOPO_GERENCIAMENTO.to_string(), ESCOPO_LEITURA.to_string()];

                // Valida antes do toast: sem credenciais não há navegador a abrir.
                if let Err(e) = conta.verificar_configuracao(escopos.clone()) {
                    let msg = format!("Falha no login: {e}");
                    self.mostrar_toast(&msg);
                    self.atualizar_estado(&msg, true);
                    return;
                }

                self.mostrar_toast("Autorizando: abrindo navegador para login do Google...");
                let sender2 = sender.clone();
                std::thread::spawn(move || {
                    let msg = match conta.entrar(escopos) {
                        Ok(()) => match conta.conta_atual() {
                            Ok(Some(info)) => format!("Conta conectada: {}", info.titulo),
                            Ok(None) => "Login concluído (conta conectada).".to_string(),
                            Err(e) => format!("Login concluído, mas falhou ao ler canal: {e}"),
                        },
                        Err(e) => format!("Falha no login: {e}"),
                    };
                    let _ = sender2.input_sender().send(Mensagem::ContaResultado(msg));
                });
            }
            Mensagem::ContaSair => {
                self.mostrar_toast("Desconectando conta...");
                let sender2 = sender.clone();
                std::thread::spawn(move || {
                    use crate::youtube_account::ContaYoutube;
                    let conta = ContaYoutube::novo();
                    let msg = match conta.sair() {
                        Ok(()) => "Conta desconectada (sessão local removida).".to_string(),
                        Err(e) => format!("Falha ao desconectar: {e}"),
                    };
                    let _ = sender2.input_sender().send(Mensagem::ContaResultado(msg));
                });
            }
            Mensagem::ContaStatus => {
                let sender2 = sender.clone();
                std::thread::spawn(move || {
                    use crate::youtube_account::ContaYoutube;
                    let conta = ContaYoutube::novo();
                    let msg = match conta.conta_atual() {
                        Ok(Some(info)) => format!("Conectado: {} ({})", info.titulo, info.id_canal),
                        Ok(None) => "Nenhuma conta conectada.".to_string(),
                        Err(e) => format!("Erro na conta: {e}"),
                    };
                    let _ = sender2.input_sender().send(Mensagem::ContaResultado(msg));
                });
            }
            Mensagem::ContaResultado(msg) => {
                self.mostrar_toast(&msg);
                self.atualizar_estado(
                    &msg,
                    msg.to_lowercase().contains("falha") || msg.to_lowercase().contains("erro"),
                );
            }
            Mensagem::Resultados {
                geracao,
                videos,
                anexar,
            } => {
                if geracao != self.geracao {
                    return;
                }

                self.carregando_mais = false;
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
                    self.carregar_consulta(true, &sender);
                }
            }
            Mensagem::AbrirVideo { url, titulo, canal } => {
                self.preparar_barra();
                self.atualizar_estado(&format!("Abrindo no mpv: {titulo}"), false);
                self.segmentos.clear();
                self.ultimo_salto = None;
                self.video_atual = sponsorblock::id_de_url(&url);
                self.canal_atual = self
                    .videos
                    .iter()
                    .find(|v| v.url == url)
                    .and_then(|v| v.canal_id.clone());
                let _ = biblioteca::registrar_historico(&VideoResumo {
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
                });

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
                let wid = self.preparar_video_embutido();
                self.entrar_modo_player(&sender);

                // Após a animação do revelador, realinha a janela do mpv.
                let sender_ajuste = sender.clone();
                gtk::glib::timeout_add_local_once(Duration::from_millis(250), move || {
                    let _ = sender_ajuste.input_sender().send(Mensagem::AjustarVideo);
                });

                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = match wid {
                        Some(wid) => player::tocar_embutido(&url, wid),
                        None => player::tocar(&url),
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
                    self.revelador_video.set_reveal_child(false);
                    if let Some(video) = &self.video_embutido {
                        video.ocultar();
                    }
                    self.barra.revelador.set_reveal_child(false);
                    self.sair_modo_player();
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
                let novo = (self.volume_atual + delta).clamp(0.0, 100.0);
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
            Mensagem::IrPara(segundos) => {
                self.barra.ajustando.set(false);
                self.executar_controle(&sender, move || player::ir_para(segundos));
            }
            Mensagem::Volume(valor) => {
                let valor = valor.clamp(0.0, 100.0);
                self.volume_atual = valor;
                self.salvar_preferencias();
                let valor_u = valor.round() as u32;
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_volume(valor_u));
                }
            }
            Mensagem::Parar => {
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
                    self.barra.ajustando.set(false);
                    self.barra.revelador.set_reveal_child(false);
                    self.revelador_video.set_reveal_child(false);
                    if let Some(video) = &self.video_embutido {
                        video.ocultar();
                    }
                    self.sair_modo_player();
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
                    self.barra
                        .icone_pausa
                        .set_icon_name(Some("media-playback-start-symbolic"));

                    let proximo = if self.autoplay_ativo {
                        self.fila.first().cloned()
                    } else {
                        None
                    };

                    if let Some(proximo) = proximo {
                        self.fila.remove(0);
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
                        self.sair_modo_player();
                        self.mostrar_toast("Vídeo concluído.");
                    }
                }
                EventoPlayer::Falha(motivo) => {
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
            Mensagem::MostrarHistorico => {
                self.geracao += 1;
                self.cabecalho = "Histórico".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                let videos = biblioteca::carregar_historico();
                self.exibir_resultados(videos, None, false, &sender);
            }
            Mensagem::MostrarInscricoes => {
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = "Inscrições (RSS)".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.limpar_grade();
                self.videos.clear();
                self.atualizar_estado("Carregando inscrições por RSS…", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = biblioteca::videos_de_inscricoes().map(|v| (v, None));
                    enviar(
                        &sender,
                        Mensagem::Resultados {
                            geracao,
                            videos: resultado,
                            anexar: false,
                        },
                    );
                });
            }
            Mensagem::GerenciarInscricoes => {
                let lista = biblioteca::listar_inscricoes();
                if lista.is_empty() {
                    self.atualizar_estado(
                        "Nenhuma inscrição RSS salva. Cole uma URL de canal/feed na busca.",
                        false,
                    );
                } else {
                    self.atualizar_estado(
                        &format!("Inscrições RSS ({}): {}", lista.len(), lista.join(" | ")),
                        false,
                    );
                }
            }
            Mensagem::AbrirCanal(canal_id) => {
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = "Canal".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.limpar_grade();
                self.videos.clear();
                self.atualizar_estado("Carregando canal…", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = (|| {
                        let canais = youtube::canais_por_ids(std::slice::from_ref(&canal_id))?;
                        let canal = canais.first().ok_or_else(|| Erro::RespostaInvalida {
                            programa: "API do YouTube".to_string(),
                            motivo: "canal não encontrado".to_string(),
                        })?;
                        let uploads = canal.uploads_playlist.clone().ok_or_else(|| {
                            Erro::RespostaInvalida {
                                programa: "API do YouTube".to_string(),
                                motivo: "canal sem playlist de uploads".to_string(),
                            }
                        })?;
                        let titulo = format!(
                            "Canal: {} · {}",
                            canal.titulo,
                            formato::inscritos(canal.inscritos)
                        );
                        let videos = youtube::itens_playlist(&uploads, 50)?;
                        Ok::<_, Erro>((titulo, videos))
                    })();
                    match resultado {
                        Ok((titulo, videos)) => {
                            enviar(
                                &sender,
                                Mensagem::TituloCabecalho {
                                    geracao,
                                    texto: titulo,
                                },
                            );
                            enviar(
                                &sender,
                                Mensagem::Resultados {
                                    geracao,
                                    videos: Ok((videos, None)),
                                    anexar: false,
                                },
                            );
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
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroDuracao(v) => {
                self.duracao_busca = v;
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroAoVivo(v) => {
                self.ao_vivo_busca = v;
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::TocarFila => {
                if let Some(proximo) = self.fila.first().cloned() {
                    self.fila.remove(0);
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
                }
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
                self.atualizar_estado("Verificando atualizações no GitHub...", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let r = match atualizacao::verificar() {
                        Ok(Some(a)) => Ok(Some(format!(
                            "Nova versão {} disponível ({}): {}",
                            a.versao_nova, a.versao_atual, a.url
                        ))),
                        Ok(None) => Ok(None),
                        Err(e) => Err(e),
                    };
                    let _ = sender
                        .input_sender()
                        .send(Mensagem::ResultadoAtualizacao(r));
                });
            }
            Mensagem::ResultadoAtualizacao(r) => match r {
                Ok(Some(msg)) => self.atualizar_estado(
                    &format!("{msg} (use `rusttube atualizar --sim` para instalar)"),
                    false,
                ),
                Ok(None) => self.atualizar_estado(
                    &format!("RustTube {} já está atualizado.", env!("CARGO_PKG_VERSION")),
                    false,
                ),
                Err(e) => self.mostrar_erro("Atualização", &e),
            },
        }
    }
}

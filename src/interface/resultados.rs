// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl JanelaPrincipal {
    pub(super) fn carregar_tendencias(&mut self, sender: &ComponentSender<Self>) {
        self.ocultar_cabecalho_canal();
        self.consulta = Consulta::Tendencias;
        self.definir_nav_ativo(Some("inicio"));
        self.carregar_consulta(false, sender);
    }

    pub(super) fn ocultar_cabecalho_canal(&mut self) {
        self.cabecalho_canal.set_visible(false);
        self.canal_atual_uploads = None;
        self.modo_playlists_canal = false;
    }

    /// Recarrega a busca atual após uma mudança de filtro. Em tendências ou
    /// outras telas não faz nada.
    pub(super) fn recarregar_busca_atual(&mut self, sender: &ComponentSender<Self>) {
        match self.consulta.clone() {
            Consulta::Busca(termo)
            | Consulta::BuscaCanais(termo)
            | Consulta::BuscaPlaylists(termo) => {
                self.carregar_busca(termo, sender);
            }
            _ => {}
        }
    }

    pub(super) fn abrir_playlist(&mut self, lista: String, sender: &ComponentSender<Self>) {
        self.ocultar_cabecalho_canal();
        self.consulta = Consulta::Playlist(lista);
        self.definir_nav_ativo(None);
        self.carregar_consulta(false, sender);
    }

    pub(super) fn carregar_inscricoes(&mut self, sender: &ComponentSender<Self>) {
        self.ocultar_cabecalho_canal();
        self.geracao += 1;
        self.cabecalho = "Inscrições".to_string();
        self.proxima_pagina = None;
        self.botao_mais.set_visible(false);
        self.definir_nav_ativo(Some("inscricoes"));
        self.limpar_grade();
        self.modo_inscricoes = true;
        self.videos.clear();
        self.modo_playlists_canal = false;

        let inscricoes = biblioteca::listar_inscricoes();
        if inscricoes.is_empty() {
            self.atualizar_estado(
                "Nenhum canal inscrito. Abra um canal e use “Inscrever”, ou adicione um feed RSS.",
                false,
            );
            let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            let gerenciar = gtk::Button::with_label("Gerenciar inscrições");
            gerenciar.add_css_class("suggested-action");
            let sender_gerenciar = sender.clone();
            gerenciar.connect_clicked(move |_| {
                enviar(&sender_gerenciar, Mensagem::GerenciarInscricoes);
            });
            caixa.append(&gerenciar);
            self.grade.attach(&caixa, 0, 0, 1, 1);
            self.grade.queue_resize();
            return;
        }

        let acoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        acoes.add_css_class("inscricoes-acoes");
        acoes.set_halign(gtk::Align::Start);
        acoes.set_margin_start(6);
        acoes.set_margin_end(6);

        let recentes = gtk::Button::with_label("Vídeos recentes");
        recentes.add_css_class("suggested-action");
        recentes.set_tooltip_text(Some(
            "Junta os vídeos mais recentes de todos os canais inscritos (com cache curto)",
        ));
        let sender_recentes = sender.clone();
        recentes.connect_clicked(move |_| {
            enviar(&sender_recentes, Mensagem::MostrarVideosInscricoes);
        });
        acoes.append(&recentes);

        let gerenciar = gtk::Button::with_label("Gerenciar inscrições");
        let sender_gerenciar = sender.clone();
        gerenciar.connect_clicked(move |_| {
            enviar(&sender_gerenciar, Mensagem::GerenciarInscricoes);
        });
        acoes.append(&gerenciar);
        self.grade.attach(&acoes, 0, 0, 1, 1);

        let total = inscricoes.len();
        for (i, ins) in inscricoes.iter().enumerate() {
            let linha = super::cartoes::montar_cartao_inscricao(ins, i, sender);
            self.grade.attach(&linha, 0, i as i32 + 1, 1, 1);
        }

        let texto = if total == 1 {
            "1 canal inscrito.".to_string()
        } else {
            format!("{total} canais inscritos.")
        };
        self.atualizar_estado(&texto, false);
        self.grade.queue_resize();

        // Completa nome e avatar de inscrições antigas/importadas em segundo
        // plano, sem travar a tela. Usa a API quando configurada e recorre ao
        // título do feed RSS se a API falhar ou não estiver disponível.
        let pendentes: Vec<(String, String)> = inscricoes
            .iter()
            .filter(|ins| {
                ins.avatar.is_none()
                    || ins.nome == "Canal inscrito"
                    || ins.nome == format!("Canal {}", ins.id)
            })
            .map(|ins| (ins.id.clone(), ins.feed.clone()))
            .collect();
        if !pendentes.is_empty() {
            let sender_info = sender.clone();
            let api_configurada = youtube::configurada();
            thread::spawn(move || {
                let mut mudou = false;
                let mut sem_api: Vec<String> = pendentes.iter().map(|(id, _)| id.clone()).collect();

                if api_configurada {
                    let ids: Vec<String> = sem_api.clone();
                    for lote in ids.chunks(50) {
                        let Ok(canais) = youtube::canais_por_ids(lote) else {
                            continue;
                        };
                        for canal in canais {
                            let avatar = canal.miniatura.as_deref();
                            if biblioteca::atualizar_info_inscricao(
                                &canal.id,
                                &canal.titulo,
                                avatar,
                            )
                            .unwrap_or(false)
                            {
                                mudou = true;
                            }
                            if let Some(url) = avatar {
                                let _ = youtube::baixar_imagem_cache(
                                    url,
                                    &format!("avatar-{}", canal.id),
                                    false,
                                );
                            }
                            sem_api.retain(|id| id != &canal.id);
                        }
                    }
                }

                for (id, feed) in &pendentes {
                    if !sem_api.contains(id) {
                        continue;
                    }
                    if let Some(nome) = biblioteca::nome_do_feed(feed) {
                        if biblioteca::atualizar_info_inscricao(id, &nome, None).unwrap_or(false) {
                            mudou = true;
                        }
                    }
                }

                if mudou {
                    let _ = sender_info
                        .input_sender()
                        .send(Mensagem::InscricoesAlteradas);
                }
            });
        }
    }

    pub(super) fn carregar_busca(&mut self, termo: String, sender: &ComponentSender<Self>) {
        let termo = termo.trim().to_string();
        if let Some(r) = termo
            .strip_prefix("regiao:")
            .or_else(|| termo.strip_prefix("região:"))
        {
            let r = r.trim().to_uppercase();
            if r.len() == 2 {
                self.regiao = r.clone();
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Região definida para {r}."));
                return;
            }
        }
        if let Some(i) = termo.strip_prefix("idioma:") {
            let i = i.trim().to_string();
            if !i.is_empty() {
                self.idioma = i.clone();
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Idioma definido para {i}."));
                return;
            }
        }
        if let Some(url) = termo.strip_prefix("remover:") {
            let url = url.trim();
            match biblioteca::remover_inscricao(url) {
                Ok(()) => self.atualizar_estado("Inscrição removida (se existia).", false),
                Err(e) => self.mostrar_erro("Falha ao remover inscrição", &e),
            }
            return;
        }
        if let Some(handle) = extrair_handle(&termo) {
            self.atualizar_estado(&format!("Buscando canal {handle}…"), false);
            let sender = sender.clone();
            let handle_clone = handle.clone();
            thread::spawn(move || {
                let resultado = youtube::canal_por_handle(&handle_clone);
                match resultado {
                    Ok(Some(canal)) => enviar(&sender, Mensagem::AbrirCanal(canal.id)),
                    Ok(None) => enviar(
                        &sender,
                        Mensagem::Aviso(format!("Nenhum canal encontrado para {handle_clone}.")),
                    ),
                    Err(erro) => enviar(
                        &sender,
                        Mensagem::Aviso(format!(
                            "Não foi possível buscar o canal {handle_clone}: {erro}"
                        )),
                    ),
                }
            });
            return;
        }
        if termo.contains("feeds/videos.xml") {
            match biblioteca::adicionar_inscricao_feed(&termo) {
                Ok(ins) => self.atualizar_estado(
                    &format!(
                        "Inscrição adicionada: {}. Abra “Inscrições” no menu.",
                        ins.nome
                    ),
                    false,
                ),
                Err(e) => self.mostrar_erro("Falha ao salvar inscrição", &e),
            }
            return;
        }
        if let Some(id) = termo
            .split("/channel/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or(""))
            .filter(|s| s.starts_with("UC"))
        {
            let _ = sender
                .input_sender()
                .send(Mensagem::AbrirCanal(id.to_string()));
            return;
        }
        if let Some(usuario) = termo
            .split("/user/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or("").trim())
            .filter(|s| !s.is_empty())
        {
            self.atualizar_estado(&format!("Buscando canal /user/{usuario}…"), false);
            let sender = sender.clone();
            let usuario = usuario.to_string();
            thread::spawn(move || {
                let resultado = youtube::canal_por_usuario(&usuario);
                match resultado {
                    Ok(Some(canal)) => enviar(&sender, Mensagem::AbrirCanal(canal.id)),
                    Ok(None) => enviar(
                        &sender,
                        Mensagem::Aviso(format!("Nenhum canal encontrado para /user/{usuario}.")),
                    ),
                    Err(erro) => enviar(
                        &sender,
                        Mensagem::Aviso(format!("Não foi possível buscar /user/{usuario}: {erro}")),
                    ),
                }
            });
            return;
        }
        if let Some(nome) = termo
            .split("/c/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or("").trim())
            .filter(|s| !s.is_empty())
        {
            self.atualizar_estado(&format!("Buscando canal /c/{nome}…"), false);
            let sender = sender.clone();
            let nome = nome.to_string();
            thread::spawn(move || {
                // URLs /c/ são legadas; tenta como handle e depois como usuário.
                let resultado = match youtube::canal_por_handle(&nome) {
                    Ok(Some(canal)) => Ok(Some(canal)),
                    Ok(None) | Err(_) => youtube::canal_por_usuario(&nome),
                };
                match resultado {
                    Ok(Some(canal)) => enviar(&sender, Mensagem::AbrirCanal(canal.id)),
                    Ok(None) => enviar(
                        &sender,
                        Mensagem::Aviso(format!("Nenhum canal encontrado para /c/{nome}.")),
                    ),
                    Err(erro) => enviar(
                        &sender,
                        Mensagem::Aviso(format!("Não foi possível buscar /c/{nome}: {erro}")),
                    ),
                }
            });
            return;
        }
        if let Some(lista) = extrair_parametro_url(&termo, "list") {
            if lista.starts_with("PL")
                || lista.starts_with("UU")
                || lista.starts_with("OL")
                || lista.starts_with("RD")
                || lista.starts_with("LL")
                || lista.starts_with("FL")
            {
                self.abrir_playlist(lista, sender);
                return;
            }
        }
        if termo.contains("youtube.com/watch")
            || termo.contains("youtu.be/")
            || termo.contains("youtube.com/shorts/")
        {
            if let Some(id) = sponsorblock::id_de_url(&termo) {
                let url = format!("https://www.youtube.com/watch?v={id}");
                enviar(
                    sender,
                    Mensagem::AbrirVideo {
                        url,
                        titulo: format!("Vídeo {id}"),
                        canal: None,
                    },
                );
                return;
            }
        }
        self.ocultar_cabecalho_canal();
        self.consulta = match self.tipo_busca.as_str() {
            "channel" => Consulta::BuscaCanais(termo.clone()),
            "playlist" => Consulta::BuscaPlaylists(termo.clone()),
            _ => Consulta::Busca(termo.clone()),
        };
        self.definir_nav_ativo(None);
        let _ = biblioteca::registrar_busca(&termo);
        self.carregar_consulta(false, sender);
    }

    pub(super) fn carregar_consulta(&mut self, anexar: bool, sender: &ComponentSender<Self>) {
        let consulta = self.consulta.clone();
        let pagina = if anexar {
            self.proxima_pagina.clone()
        } else {
            self.geracao += 1;
            self.proxima_pagina = None;
            self.videos.clear();
            self.limpar_grade();
            self.botao_mais.set_visible(false);
            None
        };

        let geracao = self.geracao;
        self.cabecalho = match &consulta {
            Consulta::Tendencias => "Em alta no Brasil".to_string(),
            Consulta::Busca(termo) => format!("Resultados para “{termo}”"),
            Consulta::BuscaCanais(termo) => format!("Canais para “{termo}”"),
            Consulta::BuscaPlaylists(termo) => format!("Playlists para “{termo}”"),
            Consulta::CanalUploads(_) => self.cabecalho.clone(),
            Consulta::CanalPopulares(_) => self.cabecalho.clone(),
            Consulta::Playlist(id) => format!("Playlist {id}"),
        };
        self.atualizar_titulo_lateral();

        if !youtube::configurada() && matches!(consulta, Consulta::Tendencias) {
            self.atualizar_estado(
                "A API do YouTube não está configurada; use a busca ou configure a chave.",
                false,
            );
            return;
        }

        self.atualizar_estado(
            &if anexar {
                "Carregando mais vídeos…".to_string()
            } else {
                match &consulta {
                    Consulta::Busca(termo) => format!("Buscando por “{termo}”…"),
                    Consulta::BuscaCanais(termo) => format!("Buscando canais por “{termo}”…"),
                    Consulta::BuscaPlaylists(termo) => format!("Buscando playlists por “{termo}”…"),
                    Consulta::Tendencias => "Carregando vídeos em alta no Brasil…".to_string(),
                    Consulta::CanalUploads(_) => "Carregando vídeos do canal…".to_string(),
                    Consulta::CanalPopulares(_) => {
                        "Carregando vídeos populares do canal…".to_string()
                    }
                    Consulta::Playlist(_) => "Carregando playlist…".to_string(),
                }
            },
            false,
        );

        let sender = sender.clone();
        let ordem = self.ordem_busca.clone();
        let duracao = self.duracao_busca.clone();
        let ao_vivo = self.ao_vivo_busca;
        let definicao = self.definicao_busca.clone();
        let legenda = self.legenda_busca;
        let incorporavel = self.incorporavel_busca;
        let periodo = self.periodo_busca.clone();
        let publicado_apos = publicado_apos(&periodo);
        let regiao = self.regiao.clone();
        let idioma = self.idioma.clone();
        let categoria = self.categoria.clone();
        thread::spawn(move || {
            match &consulta {
                Consulta::BuscaCanais(termo) => {
                    let resultado = youtube::buscar_canais_pagina(
                        termo,
                        fonte::LIMITE_INTERFACE,
                        pagina.as_deref(),
                    );
                    match resultado {
                        Ok((canais, proxima_pagina)) => {
                            let _ = sender.input_sender().send(Mensagem::ResultadosCanais {
                                geracao,
                                canais,
                                proxima_pagina,
                                anexar,
                            });
                        }
                        Err(erro) => {
                            let _ = sender.input_sender().send(Mensagem::Resultados {
                                geracao,
                                videos: Err(erro),
                                anexar,
                            });
                        }
                    }
                    return;
                }
                Consulta::BuscaPlaylists(termo) => {
                    let resultado = youtube::buscar_playlists_pagina(
                        termo,
                        fonte::LIMITE_INTERFACE,
                        pagina.as_deref(),
                    );
                    match resultado {
                        Ok((playlists, proxima_pagina)) => {
                            let _ =
                                sender
                                    .input_sender()
                                    .send(Mensagem::ResultadosPlaylistsBusca {
                                        geracao,
                                        playlists,
                                        proxima_pagina,
                                        anexar,
                                    });
                        }
                        Err(erro) => {
                            let _ = sender.input_sender().send(Mensagem::Resultados {
                                geracao,
                                videos: Err(erro),
                                anexar,
                            });
                        }
                    }
                    return;
                }
                _ => {}
            }

            let resultado = match consulta {
                Consulta::Tendencias => youtube::em_alta_pagina(
                    regiao.as_str(),
                    categoria.as_deref(),
                    fonte::LIMITE_INTERFACE,
                    Some(idioma.as_str()),
                    pagina.as_deref(),
                )
                .map(|p| (p.videos, p.proxima_pagina)),
                Consulta::CanalUploads(uploads) => youtube::itens_playlist_pagina(
                    &uploads,
                    fonte::LIMITE_INTERFACE,
                    pagina.as_deref(),
                )
                .map(|p| (p.videos, p.proxima_pagina)),
                Consulta::Playlist(lista) => youtube::itens_playlist_pagina(
                    &lista,
                    fonte::LIMITE_INTERFACE,
                    pagina.as_deref(),
                )
                .map(|p| (p.videos, p.proxima_pagina)),
                Consulta::CanalPopulares(canal_id) => youtube::buscar_avancado_pagina(
                    &youtube::BuscaAvancada {
                        termo: String::new(),
                        limite: fonte::LIMITE_INTERFACE,
                        regiao: Some(regiao.clone()),
                        idioma: Some(idioma.clone()),
                        ordem: Some("viewCount".to_string()),
                        canal_id: Some(canal_id),
                        ..Default::default()
                    },
                    pagina.as_deref(),
                )
                .map(|p| (p.videos, p.proxima_pagina)),
                Consulta::BuscaCanais(_) | Consulta::BuscaPlaylists(_) => {
                    // Já tratado acima (retorno antecipado).
                    Ok((Vec::new(), None))
                }
                Consulta::Busca(termo) => {
                    // Busca usa API com paginação; fallback yt-dlp só na primeira página.
                    if youtube::configurada() {
                        let usar_filtros = ordem != "relevance"
                            || duracao != "any"
                            || ao_vivo
                            || definicao != "any"
                            || legenda
                            || incorporavel
                            || periodo != "any"
                            || categoria.is_some();
                        let r = if usar_filtros {
                            youtube::buscar_avancado_pagina(
                                &youtube::BuscaAvancada {
                                    termo: termo.clone(),
                                    limite: fonte::LIMITE_INTERFACE,
                                    regiao: Some(regiao.clone()),
                                    idioma: Some(idioma.clone()),
                                    ordem: Some(ordem.clone()),
                                    duracao: if duracao == "any" {
                                        None
                                    } else {
                                        Some(duracao.clone())
                                    },
                                    evento_ao_vivo: if ao_vivo {
                                        Some("live".to_string())
                                    } else {
                                        None
                                    },
                                    definicao: if definicao == "any" {
                                        None
                                    } else {
                                        Some(definicao.clone())
                                    },
                                    legenda: if legenda {
                                        Some("closedCaption".to_string())
                                    } else {
                                        None
                                    },
                                    incorporavel,
                                    categoria: categoria.clone(),
                                    publicado_apos: publicado_apos.clone(),
                                    ..Default::default()
                                },
                                pagina.as_deref(),
                            )
                            .map(|p| (p.videos, p.proxima_pagina))
                        } else {
                            youtube::buscar_pagina(
                                &termo,
                                fonte::LIMITE_INTERFACE,
                                pagina.as_deref(),
                                Some(idioma.as_str()),
                            )
                            .map(|p| (p.videos, p.proxima_pagina))
                        };
                        match r {
                            Ok(v) => Ok(v),
                            Err(erro) => {
                                if pagina.is_none() {
                                    let aviso = if erro.cota_excedida() {
                                        Some("Cota da API esgotada (search: 100/dia). Usando yt-dlp; tente URL/@canal ou aguarde o reset.")
                                    } else if !usar_filtros {
                                        Some("API do YouTube indisponível; usando o yt-dlp.")
                                    } else {
                                        None
                                    };
                                    if let Some(aviso) = aviso {
                                        match ytdlp::buscar(&termo, fonte::LIMITE_INTERFACE) {
                                            Ok(videos) => {
                                                enviar(&sender, Mensagem::Aviso(aviso.to_string()));
                                                Ok((videos, None))
                                            }
                                            Err(_) => Err(erro),
                                        }
                                    } else {
                                        Err(erro)
                                    }
                                } else {
                                    Err(erro)
                                }
                            }
                        }
                    } else {
                        ytdlp::buscar(&termo, fonte::LIMITE_INTERFACE).map(|v| (v, None))
                    }
                }
            };

            // Mostra a lista imediatamente e baixa as miniaturas em segundo
            // plano; antes a espera pelas 50 imagens atrasava a tela toda.
            let miniaturas = resultado.as_ref().ok().map(|(videos, _)| videos.clone());

            enviar(
                &sender,
                Mensagem::Resultados {
                    geracao,
                    videos: resultado,
                    anexar,
                },
            );

            if let Some(videos) = miniaturas {
                fonte::preparar_miniaturas(&videos);
                let _ = sender
                    .input_sender()
                    .send(Mensagem::MiniaturasProntas { geracao });
            }
        });
    }

    pub(super) fn exibir_resultados(
        &mut self,
        novos: Vec<VideoResumo>,
        proxima_pagina: Option<String>,
        anexar: bool,
        sender: &ComponentSender<Self>,
    ) {
        self.modo_playlists_canal = false;
        if !anexar {
            self.limpar_grade();
            self.videos.clear();
        }

        let inicio = self.videos.len();
        self.proxima_pagina = proxima_pagina;
        self.videos.extend(novos);

        if self.videos.is_empty() {
            self.botao_mais.set_visible(false);
            self.atualizar_estado("Nenhum vídeo encontrado.", false);
            return;
        }

        self.atualizar_colunas_pela_largura();

        let posicoes = biblioteca::posicoes_videos();
        for (indice, video) in self.videos.iter().enumerate().skip(inicio) {
            let posicao = posicoes.get(&video.id).map(|p| p.segundos);
            let removivel = self.cabecalho == "Histórico";
            let (cartao, miniatura) = montar_cartao(video, indice, sender, posicao, removivel);
            self.miniaturas.push(miniatura);
            self.fotos_aplicadas.borrow_mut().push(false);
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

        // Altura só muda se a largura/colunas mudaram; nesse caso todos os
        // cartões são atualizados de uma vez, senão apenas os novos.
        self.ajustar_altura_miniaturas(self.grade.width(), Some(inicio));

        let total = self.videos.len();
        let texto = if total == 1 {
            format!("{} · 1 vídeo", self.cabecalho)
        } else {
            format!("{} · {total} vídeos", self.cabecalho)
        };
        self.atualizar_estado(&texto, false);
        self.botao_mais.set_visible(self.proxima_pagina.is_some());

        self.grade.queue_resize();
        if self.modo_player {
            self.atualizar_lateral(sender);
        }
        if !anexar {
            let rolagem = self.rolagem.clone();
            gtk::glib::idle_add_local_once(move || {
                rolagem.vadjustment().set_value(0.0);
            });
        }
    }

    pub(super) fn mostrar_fila(&mut self, sender: &ComponentSender<Self>) {
        self.salvar_posicao_atual();
        self.ocultar_cabecalho_canal();
        self.geracao += 1;
        self.cabecalho = "Assistir depois".to_string();
        self.proxima_pagina = None;
        self.botao_mais.set_visible(false);
        self.definir_nav_ativo(Some("fila"));
        self.modo_playlists_canal = false;
        self.videos.clear();
        self.renderizar_fila(sender);
    }

    /// Redesenha a seção "Assistir depois" a partir de `fila_manual`.
    pub(super) fn renderizar_fila(&mut self, sender: &ComponentSender<Self>) {
        self.limpar_grade();
        self.modo_fila = true;

        let videos = self.fila_manual.clone();
        if videos.is_empty() {
            self.atualizar_estado(
                "A fila está vazia. Use o botão + nos cartões ou “Adicionar a Assistir depois” no player.",
                false,
            );
            let aviso = gtk::Label::new(Some("Nenhum vídeo em Assistir depois."));
            aviso.add_css_class("meta");
            aviso.set_margin_top(24);
            self.grade.attach(&aviso, 0, 0, 1, 1);
            self.grade.queue_resize();
            return;
        }

        let total = videos.len();
        let acoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        acoes.add_css_class("fila-acoes");
        acoes.set_halign(gtk::Align::Start);
        acoes.set_margin_start(6);
        acoes.set_margin_end(6);

        let dica = gtk::Label::new(Some(
            "Use as setas para reordenar; o vídeo sai da fila ao começar a tocar.",
        ));
        dica.add_css_class("meta");
        dica.set_xalign(0.0);
        dica.set_hexpand(true);
        acoes.append(&dica);

        let limpar = gtk::Button::with_label("Limpar fila");
        limpar.add_css_class("flat");
        let sender_limpar = sender.clone();
        limpar.connect_clicked(move |_| {
            enviar(&sender_limpar, Mensagem::LimparFila);
        });
        acoes.append(&limpar);
        self.grade.attach(&acoes, 0, 0, 1, 1);

        let posicoes = biblioteca::posicoes_videos();
        for (indice, video) in videos.iter().enumerate() {
            let posicao = posicoes.get(&video.id).map(|p| p.segundos);
            let linha = super::cartoes::montar_linha_fila(video, indice, total, sender, posicao);
            self.grade.attach(&linha, 0, indice as i32 + 1, 1, 1);
        }

        let texto = if total == 1 {
            "Assistir depois · 1 vídeo".to_string()
        } else {
            format!("Assistir depois · {total} vídeos")
        };
        self.atualizar_estado(&texto, false);
        self.botao_mais.set_visible(false);
        self.grade.queue_resize();
    }

    pub(super) fn salvar_fila_manual(&self) {
        if let Err(erro) = biblioteca::salvar_fila(&self.fila_manual) {
            self.mostrar_toast(&format!("Falha ao salvar a fila: {erro}"));
        }
    }

    pub(super) fn adicionar_a_fila(&mut self, video: VideoResumo, sender: &ComponentSender<Self>) {
        if self.fila_manual.iter().any(|item| item.id == video.id) {
            self.mostrar_toast("Este vídeo já está em Assistir depois.");
            return;
        }
        if self.fila_manual.len() >= biblioteca::LIMITE_FILA {
            self.mostrar_toast(&format!(
                "A fila atingiu o limite de {} vídeos.",
                biblioteca::LIMITE_FILA
            ));
            return;
        }
        if biblioteca::fila_adicionar(&mut self.fila_manual, video) {
            self.salvar_fila_manual();
            self.mostrar_toast("Adicionado a Assistir depois.");
            if self.modo_fila {
                self.renderizar_fila(sender);
            }
        }
    }

    /// Devolve o próximo vídeo a tocar, priorizando a fila manual.
    ///
    /// O item da fila manual só sai da fila ao iniciar de fato em
    /// `IniciarVideo`; assim, cancelar o diálogo de retomada não o perde.
    pub(super) fn retirar_proximo_da_fila(&mut self) -> Option<VideoResumo> {
        if let Some(video) = self.fila_manual.first().cloned() {
            return Some(video);
        }
        if self.fila.is_empty() {
            return None;
        }
        Some(self.fila.remove(0))
    }

    pub(super) fn limpar_grade(&mut self) {
        self.modo_inscricoes = false;
        self.modo_fila = false;
        self.historico_barra.set_visible(false);
        // Incrementa a geração: o callback em andamento percebe e encerra.
        self.geracao_miniaturas
            .set(self.geracao_miniaturas.get() + 1);
        self.fotos_aplicadas.borrow_mut().clear();
        self.altura_miniatura = 0;
        while let Some(filho) = self.grade.first_child() {
            self.grade.remove(&filho);
        }
        self.miniaturas.clear();
        self.cartoes.clear();
    }

    /// Filtra os cartões do histórico por título/canal sem recriar a grade.
    pub(super) fn filtrar_historico(&self, termo: &str) {
        if self.cabecalho != "Histórico" {
            return;
        }
        let termo = termo.trim().to_lowercase();
        for (video, cartao) in self.videos.iter().zip(&self.cartoes) {
            let visivel = termo.is_empty()
                || video.titulo.to_lowercase().contains(&termo)
                || video
                    .canal
                    .as_deref()
                    .is_some_and(|canal| canal.to_lowercase().contains(&termo));
            cartao.set_visible(visivel);
        }
    }

    pub(super) fn atualizar_estado(&self, texto: &str, erro: bool) {
        self.estado.set_text(texto);

        if erro {
            self.estado.add_css_class("erro");
        } else {
            self.estado.remove_css_class("erro");
        }
    }

    pub(super) fn mostrar_erro(&self, prefixo: &str, erro: &Erro) {
        let mut texto = format!("{prefixo}: {erro}");
        if let Some(dica) = ytdlp::dica_para_erro(erro) {
            texto.push(' ');
            texto.push_str(dica);
        }
        self.atualizar_estado(&texto, true);
        eprintln!("{prefixo}: {erro}");
    }

    /// Mostra um aviso curto sobre a interface sem sobrescrever o estado da lista.
    pub(super) fn mostrar_toast(&self, texto: &str) {
        let toast = adw::Toast::new(texto);
        toast.set_timeout(3);
        self.toasts.add_toast(toast);
    }

    /// Entra no layout de "assistindo": vídeo à esquerda, recomendações à direita.
    pub(super) fn entrar_modo_player(&mut self, sender: &ComponentSender<Self>) {
        self.modo_player = true;
        self.video_recolhido.set(false);
        self.atualizar_botao_video();
        self.atualizar_titulo_lateral();
        self.revelador_video.set_vexpand(true);
        self.area_video.set_vexpand(true);
        self.filtros.set_visible(false);
        self.rolagem.set_visible(false);
        self.barra_lateral.set_visible(false);
        self.painel_assistindo.set_visible(true);
        self.coluna_direita
            .set_visible(!self.janela.is_fullscreen());
        self.atualizar_lateral(sender);
    }

    /// Volta ao layout de navegação (grade de vídeos).
    pub(super) fn sair_modo_player(&mut self, sender: &ComponentSender<Self>) {
        self.modo_player = false;
        self.video_recolhido.set(false);
        self.atualizar_botao_video();
        self.revelador_video.set_vexpand(false);
        self.area_video.set_vexpand(false);
        self.filtros.set_visible(true);
        self.rolagem.set_visible(true);
        self.barra_lateral.set_visible(true);
        self.painel_assistindo.set_visible(false);
        self.coluna_direita.set_visible(false);
        self.limpar_lateral();
        // A barra lateral volta a ocupar espaço: recalcula colunas e embed.
        let sender = sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(80), move || {
            let _ = sender.input_sender().send(Mensagem::ReflowGrade);
            let _ = sender.input_sender().send(Mensagem::AjustarVideo);
        });
    }

    /// Recomeça a lista lateral a partir dos vídeos já carregados.
    pub(super) fn atualizar_lateral(&self, sender: &ComponentSender<Self>) {
        self.limpar_lateral();

        let posicoes = biblioteca::posicoes_videos();
        let mut adicionados = 0usize;
        for video in &self.videos {
            if self.video_atual.as_deref() == Some(video.id.as_str()) {
                continue;
            }

            let posicao = posicoes.get(&video.id).map(|p| p.segundos);
            let cartao = montar_cartao_lateral(video, adicionados, sender, posicao);
            self.lista_lateral.append(&cartao);
            adicionados += 1;

            if adicionados >= 30 {
                break;
            }
        }

        if adicionados == 0 {
            let vazio = gtk::Label::new(Some("Nenhuma recomendação disponível."));
            vazio.add_css_class("meta");
            vazio.set_margin_all(12);
            vazio.set_wrap(true);
            self.lista_lateral.append(&vazio);
        }
    }

    /// Preenche título, metadados e reações do painel de detalhes.
    fn preencher_cabecalho_detalhe(&self, video: &VideoResumo) {
        self.detalhe_titulo.set_text(&video.titulo);

        let mut meta = Vec::new();
        if let Some(canal) = &video.canal {
            meta.push(canal.clone());
        }
        if let Some(vis) = video.visualizacoes {
            meta.push(formato::visualizacoes(Some(vis)));
        }
        if let Some(pub_em) = &video.publicado_em {
            if let Some(rel) = formato::tempo_relativo(pub_em) {
                meta.push(rel);
            } else {
                meta.push(pub_em.chars().take(10).collect());
            }
        }
        if let Some(espectadores) = video.espectadores_ao_vivo {
            meta.push(format!(
                "{} assistindo",
                formato::numero_compacto(espectadores)
            ));
        }
        if let Some(restricao) = &video.restricao_regional {
            meta.push(restricao.clone());
        }
        if video.incorporavel == Some(false) {
            meta.push("não incorporável".to_string());
        }
        if let Some(idioma) = &video.idioma {
            meta.push(format!("Idioma: {}", idioma.to_uppercase()));
        }
        if let Some(licenca) = &video.licenca {
            let nome = match licenca.as_str() {
                "creativeCommon" => "Licença: Creative Commons",
                "youtube" => "Licença: padrão do YouTube",
                _ => "Licença: outra",
            };
            meta.push(nome.to_string());
        }
        if video.conteudo_sintetico == Some(true) {
            meta.push("Conteúdo alterado/sintético".to_string());
        }
        self.detalhe_meta.set_text(&meta.join(" • "));

        let mut reacoes = Vec::new();
        if let Some(n) = video.curtidas {
            reacoes.push(format!("👍 {}", formato::curtidas(n)));
        }
        if let Some(n) = video.contagem_comentarios {
            reacoes.push(format!("💬 {}", formato::comentarios(n)));
        }
        let reacoes = reacoes.join("  •  ");
        self.detalhe_curtidas.set_text(&reacoes);
        self.detalhe_curtidas.set_visible(!reacoes.is_empty());
    }

    pub(super) fn preparar_painel_assistindo(&mut self, video: &VideoResumo) {
        self.preencher_cabecalho_detalhe(video);

        let descricao = video
            .descricao
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .unwrap_or("Sem descrição disponível.")
            .to_string();
        self.definir_descricao(descricao);

        self.limpar_comentarios();
        self.comentarios_status.set_text("Carregando comentários…");
        self.comentarios_status.set_visible(true);
        self.botao_mais_comentarios.set_visible(false);
        self.botao_mais_comentarios.set_sensitive(true);
        self.comentarios_proxima_pagina = None;
        // Cada vídeo começa com o painel no topo, para o vídeo aparecer.
        self.painel_assistindo.vadjustment().set_value(0.0);
    }

    /// Recolhe o vídeo para cima (ou o reexibe) no modo "assistindo".
    pub(super) fn definir_video_recolhido(&self, recolhido: bool, sender: &ComponentSender<Self>) {
        if self.video_recolhido.get() == recolhido {
            return;
        }
        self.video_recolhido.set(recolhido);
        self.atualizar_botao_video();

        if recolhido {
            // A janela X11 não é recortada pelo GTK: esconde antes de animar.
            if let Some(video) = &self.video_embutido {
                video.ocultar();
            }
            self.revelador_video.set_reveal_child(false);
            self.revelador_video.set_vexpand(false);
            self.area_video.set_vexpand(false);
        } else {
            self.revelador_video.set_reveal_child(true);
            self.revelador_video.set_vexpand(true);
            self.area_video.set_vexpand(true);
            // Reexibe só depois da animação, para a janela X11 não "piscar"
            // no meio do movimento.
            let sender = sender.clone();
            gtk::glib::timeout_add_local_once(Duration::from_millis(220), move || {
                let _ = sender.input_sender().send(Mensagem::MostrarVideo);
            });
        }
    }

    /// Reage à rolagem dos comentários com histerese para não piscar.
    pub(super) fn ajustar_video_por_rolagem(&self, valor: f64, sender: &ComponentSender<Self>) {
        if !self.modo_player || self.janela.is_fullscreen() {
            return;
        }
        if !self.video_recolhido.get() && valor > 12.0 {
            self.definir_video_recolhido(true, sender);
        } else if self.video_recolhido.get() && valor <= 0.5 {
            self.definir_video_recolhido(false, sender);
        }
    }

    /// Mantém ícone e dica do botão de vídeo coerentes com o estado.
    pub(super) fn atualizar_botao_video(&self) {
        let recolhido = self.video_recolhido.get();
        let (icone, dica) = if recolhido {
            ("view-reveal-symbolic", "Mostrar vídeo")
        } else {
            (
                "view-conceal-symbolic",
                "Ocultar vídeo para ver os comentários",
            )
        };
        self.barra.icone_video.set_icon_name(Some(icone));
        self.barra.botao_video.set_tooltip_text(Some(dica));
    }

    pub(super) fn aplicar_detalhes_video(&mut self, video: &VideoResumo) {
        self.preencher_cabecalho_detalhe(video);

        let descricao = video
            .descricao
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .unwrap_or("Sem descrição disponível.")
            .to_string();
        self.definir_descricao(descricao);
    }

    fn definir_descricao(&mut self, descricao: String) {
        self.descricao_completa = descricao;
        self.descricao_expandida = false;
        self.atualizar_descricao();
        self.preencher_capitulos();
    }

    fn preencher_capitulos(&mut self) {
        // Mantém o primeiro filho (título "Capítulos") e remove os botões.
        let mut filho = self.capitulos_box.first_child();
        let primeiro = filho.clone();
        while let Some(widget) = filho {
            let proximo = widget.next_sibling();
            if Some(&widget) != primeiro.as_ref() {
                self.capitulos_box.remove(&widget);
            }
            filho = proximo;
        }
        let capitulos = formato::capitulos_da_descricao(&self.descricao_completa);
        self.capitulos.clear();
        self.capitulo_ativo_indice = None;
        let tem = !capitulos.is_empty();
        self.capitulos_box.set_visible(tem);
        if !tem {
            return;
        }
        for (segundos, titulo) in capitulos.into_iter().take(40) {
            self.capitulos.push((segundos, titulo.clone()));
            let rotulo = format!("{}  {}", formato::duracao(Some(segundos as u64)), titulo);
            let botao = gtk::Button::with_label(&rotulo);
            botao.add_css_class("flat");
            botao.add_css_class("botao-capitulo");
            botao.set_halign(gtk::Align::Start);
            // O rótulo pode ser longo; deixa o texto alinhado.
            if let Some(child) = botao.child() {
                if let Some(label) = child.downcast_ref::<gtk::Label>() {
                    label.set_xalign(0.0);
                    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                }
            }
            // Pula direto no player; se não houver player ativo, falha em silêncio.
            botao.connect_clicked(move |b| {
                if let Some(pai) = b.parent() {
                    let mut filho = pai.first_child();
                    while let Some(w) = filho {
                        let proximo = w.next_sibling();
                        if let Some(btn) = w.downcast_ref::<gtk::Button>() {
                            btn.remove_css_class("capitulo-ativo");
                        }
                        filho = proximo;
                    }
                }
                b.add_css_class("capitulo-ativo");
                let _ = player::ir_para(segundos);
            });
            self.capitulos_box.append(&botao);
        }
    }

    pub(super) fn alternar_descricao(&mut self) {
        self.descricao_expandida = !self.descricao_expandida;
        self.atualizar_descricao();
    }

    fn atualizar_descricao(&self) {
        let limite = 280usize;
        let chars: Vec<char> = self.descricao_completa.chars().collect();
        let longa = chars.len() > limite;
        let texto = if !self.descricao_expandida && longa {
            let mut s: String = chars.into_iter().take(limite).collect();
            s.push('…');
            s
        } else {
            self.descricao_completa.clone()
        };
        self.detalhe_descricao.set_text(&texto);
        self.botao_toggle_descricao.set_visible(longa);
        self.botao_toggle_descricao
            .set_label(if self.descricao_expandida {
                "Mostrar menos"
            } else {
                "Mostrar mais"
            });
    }

    pub(super) fn limpar_comentarios(&mut self) {
        self.caixas_respostas.clear();
        self.proximas_paginas_respostas.clear();
        while let Some(filho) = self.comentarios_box.first_child() {
            self.comentarios_box.remove(&filho);
        }
    }

    pub(super) fn mostrar_comentarios(
        &mut self,
        comentarios: &[youtube::ComentarioVideo],
        anexar: bool,
        sender: &ComponentSender<Self>,
    ) {
        if !anexar {
            self.limpar_comentarios();
        }
        if comentarios.is_empty() && !anexar {
            self.comentarios_status
                .set_text("Sem comentários públicos.");
            self.comentarios_status.set_visible(true);
            return;
        }
        if !comentarios.is_empty() {
            self.comentarios_status.set_visible(false);
        }
        for c in comentarios {
            let (card, caixa_respostas, botao_respostas) = montar_card_comentario(c, true, sender);
            if let (Some(id), Some(caixa), Some(botao)) = (&c.id, caixa_respostas, botao_respostas)
            {
                self.caixas_respostas.insert(id.clone(), (caixa, botao));
            }
            self.comentarios_box.append(&card);
        }
    }

    pub(super) fn limpar_lateral(&self) {
        while let Some(filho) = self.lista_lateral.first_child() {
            self.lista_lateral.remove(&filho);
        }
    }

    pub(super) fn atualizar_titulo_lateral(&self) {
        let texto = match &self.consulta {
            Consulta::Busca(_) | Consulta::BuscaCanais(_) | Consulta::BuscaPlaylists(_) => {
                "Resultados"
            }
            Consulta::Tendencias => "A seguir",
            Consulta::CanalUploads(_) | Consulta::CanalPopulares(_) => "Canal",
            Consulta::Playlist(_) => "Playlist",
        };
        self.titulo_lateral.set_text(texto);
    }

    pub(super) fn atualizar_colunas_pela_largura(&mut self) {
        let largura = self.grade.width();
        if largura <= 0 {
            return;
        }
        self.colunas = colunas_para_largura(largura);
        self.ajustar_altura_miniaturas(largura, None);
    }

    /// Fixa a altura mínima das molduras 16:9 conforme a largura da coluna.
    ///
    /// O `GtkAspectFrame` só aplica a proporção na alocação; a altura mínima
    /// dele continua sendo a dos selos/texto. Como o `GtkGrid` dentro do
    /// `GtkScrolledWindow` calcula a altura das linhas pela altura mínima dos
    /// cartões, sem essa medida as miniaturas colapsam para alguns pixels.
    /// `RECUO_CARTAO` é a soma das margens e do padding de `.cartao` no CSS
    /// (6px + 8px de cada lado).
    pub(super) fn ajustar_altura_miniaturas(&mut self, largura_grade: i32, novos: Option<usize>) {
        const RECUO_CARTAO: i32 = 28;
        if largura_grade <= 0 {
            return;
        }
        let colunas = self.colunas.max(1) as i32;
        let espacamento = self.grade.column_spacing() as i32;
        let largura_coluna = (largura_grade - espacamento * (colunas - 1)) / colunas;
        let largura_miniatura = (largura_coluna - RECUO_CARTAO).max(1);
        let altura = ((largura_miniatura as f64) * 9.0 / 16.0).round().max(1.0) as i32;

        if altura == self.altura_miniatura {
            // Sem mudança de largura, só os cartões recém-adicionados precisam
            // receber a altura: percorrer a grade inteira a cada página custa
            // O(n) invalidações de layout e engasga a rolagem.
            if let Some(inicio) = novos {
                for cartao in self.cartoes.iter().skip(inicio) {
                    Self::aplicar_altura_moldura(cartao, altura);
                }
            }
            return;
        }

        self.altura_miniatura = altura;
        for cartao in &self.cartoes {
            Self::aplicar_altura_moldura(cartao, altura);
        }
    }

    fn aplicar_altura_moldura(cartao: &gtk::Box, altura: i32) {
        if let Some(moldura) = cartao
            .first_child()
            .and_then(|filho| filho.downcast::<gtk::AspectFrame>().ok())
        {
            moldura.set_height_request(altura);
        }
    }

    /// Reaplica os cartões na grade quando o número de colunas muda.
    pub(super) fn reflow_grade(&mut self) {
        if self.modo_inscricoes || self.modo_fila {
            return;
        }
        let largura = self.grade.width();
        if largura <= 0 {
            return;
        }
        let novas = colunas_para_largura(largura);
        let anteriores = self.colunas;
        self.colunas = novas;
        self.ajustar_altura_miniaturas(largura, None);
        if novas == anteriores && !self.cartoes.is_empty() {
            return;
        }

        let cartoes: Vec<gtk::Box> = self.cartoes.clone();
        while let Some(filho) = self.grade.first_child() {
            self.grade.remove(&filho);
        }
        let colunas = self.colunas.max(1);
        for (indice, cartao) in cartoes.iter().enumerate() {
            self.grade.attach(
                cartao,
                (indice % colunas) as i32,
                (indice / colunas) as i32,
                1,
                1,
            );
        }
    }

    /// Atualiza as miniaturas no lugar, em lotes pequenos por frame.
    ///
    /// Aplicar dezenas de `Picture::set_filename` de uma vez satura o worker
    /// de imagens do GTK (`gdrv0`) e engasga a rolagem. A fila aplica apenas
    /// alguns cartões por frame e ignora os que já receberam foto.
    pub(super) fn atualizar_miniaturas(&self, sender: &ComponentSender<Self>) {
        // Cancela a leva anterior sem remover `SourceId` (o GTK já pode tê-la
        // encerrado, e `remove()` panica nesse caso).
        let geracao = self.geracao_miniaturas.get() + 1;
        self.geracao_miniaturas.set(geracao);

        let mut pendentes = std::collections::VecDeque::new();
        {
            let aplicadas = self.fotos_aplicadas.borrow();
            for (indice, (video, miniatura)) in
                self.videos.iter().zip(self.miniaturas.iter()).enumerate()
            {
                if aplicadas.get(indice).copied().unwrap_or(false) {
                    continue;
                }
                pendentes.push_back((indice, miniatura.clone(), video.id.clone()));
            }
        }
        if pendentes.is_empty() {
            return;
        }

        let pendentes = Rc::new(RefCell::new(pendentes));
        let aplicadas = self.fotos_aplicadas.clone();
        let grade = self.grade.clone();
        let geracao_atual = self.geracao_miniaturas.clone();
        gtk::glib::idle_add_local(move || {
            if geracao_atual.get() != geracao {
                return gtk::glib::ControlFlow::Break;
            }
            let mut pendentes = pendentes.borrow_mut();
            let mut aplicadas = aplicadas.borrow_mut();
            let mut processados = 0;
            while processados < 4 {
                let Some((indice, miniatura, id)) = pendentes.pop_front() else {
                    break;
                };
                if preencher_miniatura(&miniatura, &id) {
                    if let Some(flag) = aplicadas.get_mut(indice) {
                        *flag = true;
                    }
                }
                processados += 1;
            }
            if pendentes.is_empty() {
                grade.queue_draw();
                gtk::glib::ControlFlow::Break
            } else {
                gtk::glib::ControlFlow::Continue
            }
        });

        if self.modo_player {
            self.atualizar_lateral(sender);
        }
    }
}

/// Monta um cartão de comentário. Quando `permitir_respostas` é verdadeiro e o
/// comentário tem respostas, inclui botão "Ver respostas" e uma caixa vazia.
pub(super) fn montar_card_comentario(
    comentario: &youtube::ComentarioVideo,
    permitir_respostas: bool,
    sender: &ComponentSender<JanelaPrincipal>,
) -> (gtk::Box, Option<gtk::Box>, Option<gtk::Button>) {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 2);
    card.add_css_class("comentario");

    let topo = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let autor = gtk::Label::new(Some(&comentario.autor));
    autor.add_css_class("comentario-autor");
    autor.set_xalign(0.0);
    autor.set_hexpand(true);
    autor.set_ellipsize(gtk::pango::EllipsizeMode::End);
    topo.append(&autor);

    let mut meta_parts = Vec::new();
    if let Some(publicado) = comentario
        .publicado_em
        .as_deref()
        .and_then(formato::tempo_relativo)
    {
        meta_parts.push(publicado);
    }
    if let Some(cur) = comentario.curtidas {
        if cur > 0 {
            meta_parts.push(format!("👍 {cur}"));
        }
    }
    if let Some(resp) = comentario.respostas {
        if resp > 0 && permitir_respostas {
            meta_parts.push(format!(
                "{resp} {}",
                if resp == 1 { "resposta" } else { "respostas" }
            ));
        }
    }
    if !meta_parts.is_empty() {
        let m = gtk::Label::new(Some(&meta_parts.join(" · ")));
        m.add_css_class("meta");
        topo.append(&m);
    }
    card.append(&topo);

    let texto = gtk::Label::new(Some(&comentario.texto));
    texto.add_css_class("comentario-texto");
    texto.set_xalign(0.0);
    texto.set_wrap(true);
    texto.set_selectable(true);
    card.append(&texto);

    let mut caixa_respostas = None;
    let mut botao_respostas = None;
    if permitir_respostas {
        if let (Some(id), Some(qtd)) = (&comentario.id, comentario.respostas) {
            if qtd > 0 {
                let botao = gtk::Button::with_label(&format!(
                    "Ver {} {}",
                    qtd,
                    if qtd == 1 { "resposta" } else { "respostas" }
                ));
                botao.add_css_class("flat");
                botao.add_css_class("botao-respostas");
                botao.set_halign(gtk::Align::Start);
                let sender_click = sender.clone();
                let id_click = id.clone();
                botao.connect_clicked(move |_| {
                    enviar(
                        &sender_click,
                        Mensagem::CarregarRespostasComentario(id_click.clone()),
                    );
                });

                let caixa = gtk::Box::new(gtk::Orientation::Vertical, 6);
                caixa.add_css_class("respostas-comentario");
                caixa.set_margin_start(18);

                card.append(&botao);
                card.append(&caixa);
                caixa_respostas = Some(caixa);
                botao_respostas = Some(botao);
            }
        }
    }

    (card, caixa_respostas, botao_respostas)
}

/// Extrai um handle de canal (`@nome`) de um termo ou URL do YouTube.
pub(super) fn extrair_handle(termo: &str) -> Option<String> {
    let termo = termo.trim();
    if termo.is_empty() {
        return None;
    }
    if termo.starts_with('@') {
        let handle = termo
            .trim_start_matches('@')
            .split(&['/', '?', '&', ' '][..])
            .next()
            .unwrap_or("")
            .trim();
        if !handle.is_empty() {
            return Some(format!("@{handle}"));
        }
        return None;
    }

    let marcador = "youtube.com/@";
    let pos = termo.find(marcador)?;
    let resto = &termo[pos + marcador.len()..];
    let handle = resto
        .split(&['/', '?', '&', ' '][..])
        .next()
        .unwrap_or("")
        .trim();
    if handle.is_empty() {
        None
    } else {
        Some(format!("@{handle}"))
    }
}

/// Converte o período escolhido no filtro em um carimbo RFC 3339 para
/// `publishedAfter`. `any` ou valores desconhecidos não restringem nada.
fn publicado_apos(periodo: &str) -> Option<String> {
    let horas = match periodo {
        "hour" => 1,
        "day" => 24,
        "week" => 24 * 7,
        "month" => 24 * 30,
        _ => return None,
    };

    gtk::glib::DateTime::now_utc()
        .and_then(|agora| agora.add_hours(-horas))
        .and_then(|limite| limite.format_iso8601())
        .ok()
        .map(|texto| texto.to_string())
}

#[cfg(test)]
mod testes {
    use super::{extrair_handle, publicado_apos};

    #[test]
    fn extrai_handle_de_texto_e_url() {
        assert_eq!(extrair_handle("@Canal").as_deref(), Some("@Canal"));
        assert_eq!(
            extrair_handle("https://www.youtube.com/@Canal/videos").as_deref(),
            Some("@Canal")
        );
        assert_eq!(extrair_handle("sem handle"), None);
    }

    #[test]
    fn publicado_apos_reconhece_periodos() {
        assert!(publicado_apos("any").is_none());
        assert!(publicado_apos("desconhecido").is_none());
        let hora = publicado_apos("hour").unwrap();
        assert!(hora.contains('T'));
        assert!(publicado_apos("day").is_some());
        assert!(publicado_apos("week").is_some());
        assert!(publicado_apos("month").is_some());
    }
}

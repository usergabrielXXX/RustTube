// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

#[allow(dead_code, clippy::large_enum_variant)]
enum MsgLista {
    ResultadosVideos {
        geracao: u64,
        resultado: Result<(Vec<VideoResumo>, Option<String>), Erro>,
        anexar: bool,
        aviso: Option<String>,
    },
    ResultadosCanais {
        geracao: u64,
        resultado: Result<(Vec<youtube::CanalResumo>, Option<String>), Erro>,
        anexar: bool,
    },
    ResultadosPlaylists {
        geracao: u64,
        resultado: Result<(Vec<youtube::PlaylistResumo>, Option<String>), Erro>,
        anexar: bool,
        canal: bool,
    },
    Secoes {
        geracao: u64,
        resultado: Result<Vec<youtube::SecaoCanal>, Erro>,
    },
    CanalPronto {
        geracao: u64,
        resultado: Result<(youtube::CanalResumo, String, youtube::PaginaVideos), Erro>,
    },
    AvatarCanal {
        canal_id: String,
    },
    Comentarios {
        id: String,
        resultado: Result<youtube::PaginaComentarios, String>,
        anexar: bool,
    },
    Respostas {
        id: String,
        resultado: Result<youtube::PaginaComentarios, String>,
        anexar: bool,
    },
    Aviso(String),
    AbrirCanal(String),
    Miniaturas {
        geracao: u64,
    },
    AvataresCanais {
        geracao: u64,
    },
}

impl Backend {
    fn definir_tem_mais(&mut self, valor: bool) {
        if self.tem_mais != valor {
            self.tem_mais = valor;
            self.tem_mais_changed();
        }
    }

    fn liberar_carregamento(&mut self, geracao: u64) {
        if self.d.carregando_mais && geracao == self.d.carregando_mais_geracao {
            self.d.carregando_mais = false;
        }
    }

    pub(super) fn ocultar_cabecalho_canal(&mut self) {
        self.d.canal_visivel = false;
        self.d.canal_atual_uploads = None;
        self.d.modo_playlists_canal = false;
        self.emitir_canal();
    }

    pub(super) fn carregar_tendencias_impl(&mut self) {
        self.limpar_filtro_historico();
        self.ocultar_cabecalho_canal();
        self.d.consulta = Consulta::Tendencias;
        self.definir_nav(Some("inicio"));
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.definir_modo_player_estado(false);
        self.carregar_consulta_impl(false);
    }

    pub(super) fn recarregar_busca_atual_impl(&mut self) {
        match self.d.consulta.clone() {
            Consulta::Busca(termo)
            | Consulta::BuscaCanais(termo)
            | Consulta::BuscaPlaylists(termo) => {
                self.carregar_busca_impl(termo);
            }
            _ => {}
        }
    }

    pub(super) fn abrir_playlist_impl(&mut self, lista: String) {
        self.ocultar_cabecalho_canal();
        self.d.consulta = Consulta::Playlist(lista);
        self.definir_nav(None);
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.carregar_consulta_impl(false);
    }

    pub(super) fn carregar_busca_impl(&mut self, termo: String) {
        let termo = termo.trim().to_string();
        if let Some(r) = termo
            .strip_prefix("regiao:")
            .or_else(|| termo.strip_prefix("região:"))
        {
            let r = r.trim().to_uppercase();
            if r.len() == 2 {
                self.d.regiao = r.clone();
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Região definida para {r}."));
                return;
            }
        }
        if let Some(i) = termo.strip_prefix("idioma:") {
            let i = i.trim().to_string();
            if !i.is_empty() {
                self.d.idioma = i.clone();
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Idioma definido para {i}."));
                return;
            }
        }
        if let Some(url) = termo.strip_prefix("remover:") {
            let url = url.trim();
            match biblioteca::remover_inscricao(url) {
                Ok(()) => self.atualizar_estado("Inscrição removida (se existia).", false),
                Err(erro) => self.mostrar_erro("Falha ao remover inscrição", &erro),
            }
            return;
        }
        if let Some(handle) = extrair_handle(&termo) {
            self.atualizar_estado(&format!("Buscando canal {handle}…"), false);
            let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
            let handle_thread = handle.clone();
            thread::spawn(move || {
                let msg = match youtube::canal_por_handle(&handle_thread) {
                    Ok(Some(canal)) => MsgLista::AbrirCanal(canal.id),
                    Ok(None) => {
                        MsgLista::Aviso(format!("Nenhum canal encontrado para {handle_thread}."))
                    }
                    Err(erro) => MsgLista::Aviso(format!(
                        "Não foi possível buscar o canal {handle_thread}: {erro}"
                    )),
                };
                retorno(msg);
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
                Err(erro) => self.mostrar_erro("Falha ao salvar inscrição", &erro),
            }
            return;
        }
        if let Some(id) = termo
            .split("/channel/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or(""))
            .filter(|s| s.starts_with("UC"))
        {
            let id = id.to_string();
            self.abrir_canal_impl(id);
            return;
        }
        if let Some(usuario) = termo
            .split("/user/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or("").trim())
            .filter(|s| !s.is_empty())
        {
            let usuario = usuario.to_string();
            self.atualizar_estado(&format!("Buscando canal /user/{usuario}…"), false);
            let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
            thread::spawn(move || {
                let msg = match youtube::canal_por_usuario(&usuario) {
                    Ok(Some(canal)) => MsgLista::AbrirCanal(canal.id),
                    Ok(None) => {
                        MsgLista::Aviso(format!("Nenhum canal encontrado para /user/{usuario}."))
                    }
                    Err(erro) => {
                        MsgLista::Aviso(format!("Não foi possível buscar /user/{usuario}: {erro}"))
                    }
                };
                retorno(msg);
            });
            return;
        }
        if let Some(nome) = termo
            .split("/c/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or("").trim())
            .filter(|s| !s.is_empty())
        {
            let nome = nome.to_string();
            self.atualizar_estado(&format!("Buscando canal /c/{nome}…"), false);
            let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
            thread::spawn(move || {
                let resultado = match youtube::canal_por_handle(&nome) {
                    Ok(Some(canal)) => Ok(Some(canal)),
                    Ok(None) | Err(_) => youtube::canal_por_usuario(&nome),
                };
                let msg = match resultado {
                    Ok(Some(canal)) => MsgLista::AbrirCanal(canal.id),
                    Ok(None) => MsgLista::Aviso(format!("Nenhum canal encontrado para /c/{nome}.")),
                    Err(erro) => {
                        MsgLista::Aviso(format!("Não foi possível buscar /c/{nome}: {erro}"))
                    }
                };
                retorno(msg);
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
                self.abrir_playlist_impl(lista);
                return;
            }
        }
        if termo.contains("youtube.com/watch")
            || termo.contains("youtu.be/")
            || termo.contains("youtube.com/shorts/")
        {
            if let Some(id) = sponsorblock::id_de_url(&termo) {
                let url = format!("https://www.youtube.com/watch?v={id}");
                self.abrir_video_impl(url, format!("Vídeo {id}"), None);
                return;
            }
        }
        self.ocultar_cabecalho_canal();
        self.d.consulta = match self.d.tipo_busca.as_str() {
            "channel" => Consulta::BuscaCanais(termo.clone()),
            "playlist" => Consulta::BuscaPlaylists(termo.clone()),
            _ => Consulta::Busca(termo.clone()),
        };
        self.definir_nav(None);
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        let _ = biblioteca::registrar_busca(&termo);
        self.carregar_consulta_impl(false);
    }

    pub(super) fn carregar_consulta_impl(&mut self, anexar: bool) {
        let consulta = self.d.consulta.clone();
        let pagina = if anexar {
            self.d.proxima_pagina.clone()
        } else {
            self.d.geracao += 1;
            self.d.proxima_pagina = None;
            self.d.videos.clear();
            self.d.canais_resultados.clear();
            self.d.playlists_resultados.clear();
            self.d.modo_fila = false;
            self.d.modo_inscricoes = false;
            self.d.modo_secoes = false;
            self.d.modo_playlists_canal = false;
            self.d.resultado_tipo = match consulta {
                Consulta::BuscaCanais(_) => "canais".to_string(),
                Consulta::BuscaPlaylists(_) => "playlists".to_string(),
                _ => "videos".to_string(),
            };
            None
        };

        let geracao = self.d.geracao;
        let cabecalho = match &consulta {
            Consulta::Tendencias => "Em alta no Brasil".to_string(),
            Consulta::Busca(termo) => format!("Resultados para “{termo}”"),
            Consulta::BuscaCanais(termo) => format!("Canais para “{termo}”"),
            Consulta::BuscaPlaylists(termo) => format!("Playlists para “{termo}”"),
            Consulta::CanalUploads(_) | Consulta::CanalPopulares(_) => self.cabecalho.to_string(),
            Consulta::Playlist(id) => format!("Playlist {id}"),
        };
        self.definir_cabecalho(&cabecalho);

        if !youtube::configurada() && matches!(consulta, Consulta::Tendencias) {
            self.atualizar_estado(
                "A API do YouTube não está configurada; use a busca ou configure a chave.",
                false,
            );
            self.definir_tem_mais(false);
            self.emitir_itens();
            return;
        }

        let carregando = if anexar {
            "Carregando mais vídeos…".to_string()
        } else {
            match &consulta {
                Consulta::Busca(termo) => format!("Buscando por “{termo}”…"),
                Consulta::BuscaCanais(termo) => format!("Buscando canais por “{termo}”…"),
                Consulta::BuscaPlaylists(termo) => format!("Buscando playlists por “{termo}”…"),
                Consulta::Tendencias => "Carregando vídeos em alta no Brasil…".to_string(),
                Consulta::CanalUploads(_) => "Carregando vídeos do canal…".to_string(),
                Consulta::CanalPopulares(_) => "Carregando vídeos populares do canal…".to_string(),
                Consulta::Playlist(_) => "Carregando playlist…".to_string(),
            }
        };
        self.atualizar_estado(&carregando, false);
        self.definir_tem_mais(false);
        self.emitir_itens();

        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        let retorno_miniaturas =
            self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        let ordem = self.d.ordem_busca.clone();
        let duracao = self.d.duracao_busca.clone();
        let ao_vivo = self.d.ao_vivo_busca;
        let definicao = self.d.definicao_busca.clone();
        let legenda = self.d.legenda_busca;
        let incorporavel = self.d.incorporavel_busca;
        let periodo = self.d.periodo_busca.clone();
        let publicado_apos = publicado_apos(&periodo);
        let regiao = self.d.regiao.clone();
        let idioma = self.d.idioma.clone();
        let categoria = self.d.categoria.clone();

        thread::spawn(move || {
            match &consulta {
                Consulta::BuscaCanais(termo) => {
                    let resultado = youtube::buscar_canais_pagina(
                        termo,
                        fonte::LIMITE_INTERFACE,
                        pagina.as_deref(),
                    );
                    retorno(MsgLista::ResultadosCanais {
                        geracao,
                        resultado,
                        anexar,
                    });
                    return;
                }
                Consulta::BuscaPlaylists(termo) => {
                    let resultado = youtube::buscar_playlists_pagina(
                        termo,
                        fonte::LIMITE_INTERFACE,
                        pagina.as_deref(),
                    );
                    retorno(MsgLista::ResultadosPlaylists {
                        geracao,
                        resultado,
                        anexar,
                        canal: false,
                    });
                    return;
                }
                _ => {}
            }

            let mut aviso = None;
            let resultado: Result<(Vec<VideoResumo>, Option<String>), Erro> = match consulta {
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
                Consulta::BuscaCanais(_) | Consulta::BuscaPlaylists(_) => Ok((Vec::new(), None)),
                Consulta::Busca(termo) => {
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
                                    let aviso_texto = if erro.cota_excedida() {
                                        Some("Cota da API esgotada (search: 100/dia). Usando yt-dlp; tente URL/@canal ou aguarde o reset.")
                                    } else if !usar_filtros {
                                        Some("API do YouTube indisponível; usando o yt-dlp.")
                                    } else {
                                        None
                                    };
                                    if let Some(texto) = aviso_texto {
                                        match ytdlp::buscar(&termo, fonte::LIMITE_INTERFACE) {
                                            Ok(videos) => {
                                                aviso = Some(texto.to_string());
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

            let miniaturas = resultado.as_ref().ok().map(|(videos, _)| videos.clone());
            retorno(MsgLista::ResultadosVideos {
                geracao,
                resultado,
                anexar,
                aviso,
            });
            if let Some(videos) = miniaturas {
                fonte::preparar_miniaturas(&videos);
                retorno_miniaturas(MsgLista::Miniaturas { geracao });
            }
        });
    }

    fn tratar_msg_lista(&mut self, msg: MsgLista) {
        match msg {
            MsgLista::ResultadosVideos {
                geracao,
                resultado,
                anexar,
                aviso,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.d.geracao {
                    return;
                }
                if let Some(aviso) = aviso {
                    self.mostrar_toast(&aviso);
                }
                match resultado {
                    Ok((videos, proxima_pagina)) => {
                        self.exibir_resultados_impl(videos, proxima_pagina, anexar)
                    }
                    Err(erro) => self.mostrar_erro("Não foi possível carregar", &erro),
                }
            }
            MsgLista::ResultadosCanais {
                geracao,
                resultado,
                anexar,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.d.geracao {
                    return;
                }
                match resultado {
                    Ok((canais, proxima)) => {
                        self.aplicar_resultados_canais(canais, proxima, anexar)
                    }
                    Err(erro) => self.mostrar_erro("Não foi possível carregar", &erro),
                }
            }
            MsgLista::ResultadosPlaylists {
                geracao,
                resultado,
                anexar,
                canal,
            } => {
                self.liberar_carregamento(geracao);
                if geracao != self.d.geracao {
                    return;
                }
                match resultado {
                    Ok((playlists, proxima)) => {
                        self.aplicar_resultados_playlists(playlists, proxima, anexar, canal)
                    }
                    Err(erro) => {
                        if canal {
                            self.atualizar_estado(
                                &format!("Não foi possível carregar playlists: {erro}"),
                                true,
                            );
                        } else {
                            self.mostrar_erro("Não foi possível carregar", &erro);
                        }
                    }
                }
            }
            MsgLista::Secoes { geracao, resultado } => {
                self.liberar_carregamento(geracao);
                if geracao != self.d.geracao {
                    return;
                }
                match resultado {
                    Ok(secoes) => {
                        self.d.modo_secoes = true;
                        self.d.modo_inscricoes = false;
                        self.d.modo_playlists_canal = false;
                        self.d.modo_fila = false;
                        if secoes.is_empty() {
                            self.d.secoes_lista.clear();
                            self.atualizar_estado("Este canal não tem seções públicas.", false);
                            self.emitir_itens();
                            return;
                        }
                        self.d.secoes_lista = secoes
                            .into_iter()
                            .map(|secao| {
                                (
                                    secao.id,
                                    secao.titulo.unwrap_or_else(|| "(sem título)".to_string()),
                                    secao.tipo,
                                )
                            })
                            .collect();
                        let total = self.d.secoes_lista.len();
                        self.atualizar_estado(&format!("{total} seções do canal."), false);
                        self.definir_tem_mais(false);
                        self.emitir_itens();
                    }
                    Err(erro) => {
                        self.atualizar_estado(&format!("Falha ao carregar seções: {erro}"), true);
                    }
                }
            }
            MsgLista::CanalPronto { geracao, resultado } => {
                self.liberar_carregamento(geracao);
                if geracao != self.d.geracao {
                    return;
                }
                match resultado {
                    Ok((canal, uploads, pagina)) => {
                        self.d.canal_atual = Some(canal.id.clone());
                        self.d.canal_atual_uploads = Some(uploads.clone());
                        self.d.canal_info = Some(canal.clone());
                        self.d.canal_visivel = true;
                        self.definir_cabecalho(&format!("Canal: {}", canal.titulo));
                        self.emitir_canal();
                        if let Some(url) = canal.miniatura.clone() {
                            let id = canal.id.clone();
                            let retorno = self
                                .retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
                            thread::spawn(move || {
                                let _ = youtube::baixar_imagem_cache(
                                    &url,
                                    &format!("avatar-{id}"),
                                    false,
                                );
                                retorno(MsgLista::AvatarCanal { canal_id: id });
                            });
                        }
                        self.d.consulta = Consulta::CanalUploads(uploads);
                        self.exibir_resultados_impl(pagina.videos, pagina.proxima_pagina, false);
                    }
                    Err(erro) => self.mostrar_erro("Não foi possível carregar", &erro),
                }
            }
            MsgLista::AvatarCanal { canal_id } => {
                if self.d.canal_atual.as_deref() == Some(canal_id.as_str()) {
                    self.emitir_canal();
                }
            }
            MsgLista::Comentarios {
                id,
                resultado,
                anexar,
            } => {
                if self.d.video_atual.as_deref() != Some(id.as_str()) {
                    return;
                }
                self.d.comentarios_mais_sensivel = true;
                match resultado {
                    Ok(pagina) => {
                        self.mostrar_comentarios_impl(&pagina.comentarios, anexar);
                        self.d.comentarios_proxima_pagina = pagina.proxima_pagina;
                        self.d.comentarios_mais_visivel =
                            self.d.comentarios_proxima_pagina.is_some();
                        if anexar && self.d.comentarios_proxima_pagina.is_none() {
                            self.d.comentarios_status_visivel = false;
                        }
                        self.emitir_comentarios();
                    }
                    Err(erro) => {
                        if !anexar {
                            self.limpar_comentarios_impl();
                        }
                        self.d.comentarios_status =
                            format!("Não foi possível carregar comentários: {erro}");
                        self.d.comentarios_status_visivel = true;
                        self.d.comentarios_mais_visivel = false;
                        self.emitir_comentarios();
                    }
                }
            }
            MsgLista::Respostas {
                id,
                resultado,
                anexar,
            } => {
                if self.d.video_atual.is_none() {
                    return;
                }
                let Some(estado) = self.d.respostas_comentarios.get_mut(&id) else {
                    return;
                };
                match resultado {
                    Ok(pagina) => {
                        estado.itens.extend(pagina.comentarios.iter().cloned());
                        estado.aberto = true;
                        if let Some(proxima) = pagina.proxima_pagina {
                            estado.proxima = Some(proxima);
                            estado.rotulo = "Carregar mais respostas".to_string();
                            estado.sensivel = true;
                            estado.visivel = true;
                        } else {
                            estado.proxima = None;
                            if pagina.comentarios.is_empty() && !anexar {
                                estado.rotulo = "Sem respostas".to_string();
                                estado.sensivel = false;
                                estado.visivel = true;
                            } else {
                                estado.visivel = false;
                                estado.sensivel = true;
                            }
                        }
                    }
                    Err(_) => {
                        estado.rotulo = "Falha ao carregar respostas".to_string();
                        estado.sensivel = true;
                        estado.visivel = true;
                    }
                }
                self.emitir_comentarios();
            }
            MsgLista::Aviso(texto) => self.mostrar_toast(&texto),
            MsgLista::AbrirCanal(id) => self.abrir_canal_impl(id),
            MsgLista::Miniaturas { geracao } => {
                if geracao == self.d.geracao {
                    self.miniaturas_versao = self.miniaturas_versao.wrapping_add(1);
                    self.miniaturas_versao_changed();
                    self.emitir_itens();
                }
            }
            MsgLista::AvataresCanais { geracao } => {
                if geracao == self.d.geracao {
                    self.emitir_itens();
                }
            }
        }
    }

    pub(super) fn exibir_resultados_impl(
        &mut self,
        novos: Vec<VideoResumo>,
        proxima_pagina: Option<String>,
        anexar: bool,
    ) {
        self.d.modo_playlists_canal = false;
        self.d.modo_fila = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        if self.d.resultado_tipo != "videos" {
            self.d.resultado_tipo = "videos".to_string();
        }
        if !anexar {
            self.d.videos.clear();
        }
        self.d.proxima_pagina = proxima_pagina;
        self.d.videos.extend(novos);
        if self.d.videos.is_empty() {
            self.definir_tem_mais(false);
            self.atualizar_estado("Nenhum vídeo encontrado.", false);
            self.emitir_itens();
            return;
        }
        let total = self.d.videos.len();
        let texto = if total == 1 {
            format!("{} · 1 vídeo", self.cabecalho)
        } else {
            format!("{} · {total} vídeos", self.cabecalho)
        };
        self.atualizar_estado(&texto, false);
        self.definir_tem_mais(self.d.proxima_pagina.is_some());
        self.emitir_itens();
    }

    fn aplicar_resultados_canais(
        &mut self,
        canais: Vec<youtube::CanalResumo>,
        proxima: Option<String>,
        anexar: bool,
    ) {
        if !anexar {
            self.d.modo_fila = false;
            self.d.modo_inscricoes = false;
            self.d.modo_secoes = false;
            self.d.modo_playlists_canal = false;
            self.d.videos.clear();
            self.d.canais_resultados.clear();
        }
        self.d.resultado_tipo = "canais".to_string();
        self.d.canais_resultados.extend(canais);
        self.d.proxima_pagina = proxima;
        let total = self.d.canais_resultados.len();
        if total == 0 {
            self.atualizar_estado("Nenhum canal encontrado.", false);
        } else {
            self.atualizar_estado(&format!("{total} canais encontrados."), false);
        }
        self.definir_tem_mais(self.d.proxima_pagina.is_some());
        self.emitir_itens();

        let avatar_downloads: Vec<(String, String)> = self
            .d
            .canais_resultados
            .iter()
            .filter_map(|canal| canal.miniatura.clone().map(|url| (url, canal.id.clone())))
            .filter(|(_, id)| !youtube::caminho_miniatura(&format!("avatar-{id}")).is_file())
            .collect();
        if !avatar_downloads.is_empty() {
            let geracao = self.d.geracao;
            let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
            thread::spawn(move || {
                for (url, id) in avatar_downloads {
                    let _ = youtube::baixar_imagem_cache(&url, &format!("avatar-{id}"), false);
                }
                retorno(MsgLista::AvataresCanais { geracao });
            });
        }
    }

    fn aplicar_resultados_playlists(
        &mut self,
        playlists: Vec<youtube::PlaylistResumo>,
        proxima: Option<String>,
        anexar: bool,
        canal: bool,
    ) {
        if !anexar {
            self.d.modo_fila = false;
            self.d.modo_inscricoes = false;
            self.d.modo_secoes = false;
            self.d.videos.clear();
            self.d.playlists_resultados.clear();
        }
        self.d.resultado_tipo = "playlists".to_string();
        self.d.modo_playlists_canal = canal;
        self.d.playlists_resultados.extend(playlists);
        self.d.proxima_pagina = proxima;
        let total = self.d.playlists_resultados.len();
        if total == 0 {
            if canal {
                self.atualizar_estado("Este canal não tem playlists públicas.", false);
            } else {
                self.atualizar_estado("Nenhuma playlist encontrada.", false);
            }
        } else if canal {
            self.atualizar_estado(&format!("{total} playlists carregadas."), false);
        } else {
            self.atualizar_estado(&format!("{total} playlists encontradas."), false);
        }
        self.definir_tem_mais(self.d.proxima_pagina.is_some());
        self.emitir_itens();
    }

    pub(super) fn carregar_inscricoes_impl(&mut self) {
        self.limpar_filtro_historico();
        self.ocultar_cabecalho_canal();
        self.d.geracao += 1;
        self.definir_cabecalho("Inscrições");
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.definir_nav(Some("inscricoes"));
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.modo_fila = false;
        self.d.modo_secoes = false;
        self.d.modo_playlists_canal = false;
        self.d.resultado_tipo = "videos".to_string();
        self.d.videos.clear();
        self.d.inscricoes_lista = biblioteca::listar_inscricoes();
        self.d.modo_inscricoes = true;
        self.definir_modo_player_estado(false);
        if let Some(video) = &self.d.video_embutido {
            video.ocultar();
        }

        if self.d.inscricoes_lista.is_empty() {
            self.atualizar_estado(
                "Nenhum canal inscrito. Abra um canal e use “Inscrever”, ou adicione um feed RSS.",
                false,
            );
            self.emitir_itens();
            return;
        }

        let total = self.d.inscricoes_lista.len();
        let texto = if total == 1 {
            "1 canal inscrito.".to_string()
        } else {
            format!("{total} canais inscritos.")
        };
        self.atualizar_estado(&texto, false);
        self.emitir_itens();

        let pendentes: Vec<(String, String)> = self
            .d
            .inscricoes_lista
            .iter()
            .filter(|ins| {
                ins.avatar.is_none()
                    || ins.nome == "Canal inscrito"
                    || ins.nome == format!("Canal {}", ins.id)
            })
            .map(|ins| (ins.id.clone(), ins.feed.clone()))
            .collect();
        if !pendentes.is_empty() {
            let retorno = self.retorno(|b: &mut Backend, mudou: bool| {
                if mudou && b.cabecalho.to_string() == "Inscrições" {
                    b.carregar_inscricoes_impl();
                }
            });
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
                retorno(mudou);
            });
        }
    }

    pub(super) fn mostrar_videos_inscricoes_impl(&mut self) {
        self.limpar_filtro_historico();
        self.ocultar_cabecalho_canal();
        self.d.geracao += 1;
        let geracao = self.d.geracao;
        self.definir_cabecalho("Vídeos recentes das inscrições");
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.definir_nav(Some("inscricoes"));
        self.d.modo_fila = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.modo_playlists_canal = false;
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.resultado_tipo = "videos".to_string();
        self.d.videos.clear();
        self.definir_modo_player_estado(false);
        if let Some(video) = &self.d.video_embutido {
            video.ocultar();
        }
        self.atualizar_estado("Carregando vídeos recentes das inscrições…", false);
        self.emitir_itens();

        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        let retorno_miniaturas =
            self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        thread::spawn(move || {
            let resultado = biblioteca::videos_de_inscricoes();
            let miniaturas = resultado.as_ref().ok().cloned();
            retorno(MsgLista::ResultadosVideos {
                geracao,
                resultado: resultado.map(|v| (v, None)),
                anexar: false,
                aviso: None,
            });
            if let Some(videos) = miniaturas {
                fonte::preparar_miniaturas(&videos);
                retorno_miniaturas(MsgLista::Miniaturas { geracao });
            }
        });
    }

    pub(super) fn mostrar_feed_inscricao_impl(
        &mut self,
        nome: String,
        feed: String,
        canal_id: String,
    ) {
        self.limpar_filtro_historico();
        self.ocultar_cabecalho_canal();
        self.d.geracao += 1;
        let geracao = self.d.geracao;
        self.definir_cabecalho(&format!("Inscrição: {nome}"));
        self.d.canal_atual = Some(canal_id);
        self.d.modo_playlists_canal = false;
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.definir_nav(Some("inscricoes"));
        self.d.modo_fila = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.resultado_tipo = "videos".to_string();
        self.d.videos.clear();
        self.definir_modo_player_estado(false);
        if let Some(video) = &self.d.video_embutido {
            video.ocultar();
        }
        self.atualizar_estado("Carregando vídeos do canal (RSS)…", false);
        self.emitir_itens();

        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        thread::spawn(move || {
            let resultado = biblioteca::videos_de_feed(&feed);
            retorno(MsgLista::ResultadosVideos {
                geracao,
                resultado: resultado.map(|v| (v, None)),
                anexar: false,
                aviso: None,
            });
        });
    }

    pub(super) fn mostrar_fila_impl(&mut self) {
        self.salvar_posicao_atual();
        self.limpar_filtro_historico();
        self.ocultar_cabecalho_canal();
        self.d.geracao += 1;
        self.definir_cabecalho("Assistir depois");
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.definir_nav(Some("fila"));
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.modo_playlists_canal = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.resultado_tipo = "videos".to_string();
        self.d.videos.clear();
        self.definir_modo_player_estado(false);
        if let Some(video) = &self.d.video_embutido {
            video.ocultar();
        }
        self.renderizar_fila_impl();
    }

    pub(super) fn renderizar_fila_impl(&mut self) {
        self.d.modo_fila = true;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        if self.d.fila_manual.is_empty() {
            self.d.modo_fila = true;
            self.atualizar_estado(
                "A fila está vazia. Use o botão + nos cartões ou “Adicionar a Assistir depois” no player.",
                false,
            );
            self.definir_tem_mais(false);
            self.emitir_itens();
            return;
        }
        let total = self.d.fila_manual.len();
        let texto = if total == 1 {
            "Assistir depois · 1 vídeo".to_string()
        } else {
            format!("Assistir depois · {total} vídeos")
        };
        self.atualizar_estado(&texto, false);
        self.definir_tem_mais(false);
        self.emitir_itens();
    }

    pub(super) fn salvar_fila_manual_impl(&mut self) {
        if let Err(erro) = biblioteca::salvar_fila(&self.d.fila_manual) {
            self.mostrar_toast(&format!("Falha ao salvar a fila: {erro}"));
        }
    }

    pub(super) fn adicionar_video_fila(&mut self, video: VideoResumo) {
        if self.d.fila_manual.iter().any(|item| item.id == video.id) {
            self.mostrar_toast("Este vídeo já está em Assistir depois.");
            return;
        }
        if self.d.fila_manual.len() >= biblioteca::LIMITE_FILA {
            self.mostrar_toast(&format!(
                "A fila atingiu o limite de {} vídeos.",
                biblioteca::LIMITE_FILA
            ));
            return;
        }
        if biblioteca::fila_adicionar(&mut self.d.fila_manual, video) {
            self.salvar_fila_manual_impl();
            self.mostrar_toast("Adicionado a Assistir depois.");
            if self.d.modo_fila {
                self.renderizar_fila_impl();
            }
        }
    }

    pub(super) fn retirar_proximo_da_fila(&mut self) -> Option<VideoResumo> {
        if let Some(video) = self.d.fila_manual.first().cloned() {
            return Some(video);
        }
        if self.d.fila.is_empty() {
            return None;
        }
        Some(self.d.fila.remove(0))
    }

    pub(super) fn mostrar_historico_impl(&mut self) {
        self.salvar_posicao_atual();
        self.ocultar_cabecalho_canal();
        self.d.geracao += 1;
        self.definir_cabecalho("Histórico");
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.definir_nav(Some("historico"));
        self.d.modo_historico = true;
        self.definir_historico_visivel(true);
        self.d.modo_fila = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.modo_playlists_canal = false;
        self.d.resultado_tipo = "videos".to_string();
        self.definir_modo_player_estado(false);
        if let Some(video) = &self.d.video_embutido {
            video.ocultar();
        }
        let videos = biblioteca::carregar_historico();
        self.exibir_resultados_impl(videos, None, false);
        self.atualizar_estado_historico();
        self.emitir_itens();
    }

    pub(super) fn remover_do_historico_impl(&mut self, id: &str) {
        match biblioteca::remover_historico(id) {
            Ok(true) => {
                self.d.geracao += 1;
                self.definir_cabecalho("Histórico");
                let videos = biblioteca::carregar_historico();
                self.exibir_resultados_impl(videos, None, false);
                self.atualizar_estado_historico();
                self.emitir_itens();
                self.mostrar_toast("Vídeo removido do histórico.");
            }
            Ok(false) => {}
            Err(erro) => self.mostrar_erro("Falha ao remover do histórico", &erro),
        }
    }

    pub(super) fn confirmar_limpar_historico_impl(&mut self) {
        self.fechar_dialogo_impl();
        if let Err(erro) = biblioteca::limpar_historico() {
            self.mostrar_erro("Falha ao limpar o histórico", &erro);
            return;
        }
        self.d.geracao += 1;
        self.definir_cabecalho("Histórico");
        self.d.historico_filtro.clear();
        self.historico_limpar_seq = self.historico_limpar_seq.wrapping_add(1);
        self.historico_limpar_seq_changed();
        self.exibir_resultados_impl(Vec::new(), None, false);
        self.atualizar_estado_historico();
        self.emitir_itens();
        self.mostrar_toast("Histórico limpo.");
    }

    pub(super) fn abrir_canal_impl(&mut self, canal_id: String) {
        self.limpar_filtro_historico();
        self.d.geracao += 1;
        let geracao = self.d.geracao;
        self.definir_cabecalho("Canal");
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.definir_nav(None);
        self.d.modo_fila = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.modo_playlists_canal = false;
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.resultado_tipo = "videos".to_string();
        self.d.videos.clear();
        self.d.canais_resultados.clear();
        self.d.playlists_resultados.clear();
        self.d.canal_visivel = false;
        self.d.canal_info = None;
        self.d.canal_atual = Some(canal_id.clone());
        self.emitir_canal();
        self.atualizar_estado("Carregando canal…", false);
        self.emitir_itens();

        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        thread::spawn(move || {
            let resultado = (|| {
                let canais = youtube::canais_por_ids(std::slice::from_ref(&canal_id))?;
                let canal = canais
                    .into_iter()
                    .next()
                    .ok_or_else(|| Erro::RespostaInvalida {
                        programa: "API do YouTube".to_string(),
                        motivo: "canal não encontrado".to_string(),
                    })?;
                let uploads =
                    canal
                        .uploads_playlist
                        .clone()
                        .ok_or_else(|| Erro::RespostaInvalida {
                            programa: "API do YouTube".to_string(),
                            motivo: "canal sem playlist de uploads".to_string(),
                        })?;
                let pagina =
                    youtube::itens_playlist_pagina(&uploads, fonte::LIMITE_INTERFACE, None)?;
                Ok::<_, Erro>((canal, uploads, pagina))
            })();
            retorno(MsgLista::CanalPronto { geracao, resultado });
        });
    }

    pub(super) fn mostrar_uploads_canal_impl(&mut self) {
        let Some(uploads) = self.d.canal_atual_uploads.clone() else {
            return;
        };
        self.d.modo_playlists_canal = false;
        self.d.consulta = Consulta::CanalUploads(uploads);
        self.carregar_consulta_impl(false);
    }

    pub(super) fn mostrar_populares_canal_impl(&mut self) {
        let Some(canal_id) = self.d.canal_atual.clone() else {
            return;
        };
        if !youtube::configurada() {
            self.mostrar_toast("A API do YouTube não está configurada.");
            return;
        }
        self.d.modo_playlists_canal = false;
        self.d.consulta = Consulta::CanalPopulares(canal_id);
        self.carregar_consulta_impl(false);
    }

    pub(super) fn inscrever_canal_atual_impl(&mut self) {
        let Some(canal_id) = self.d.canal_atual.clone() else {
            self.mostrar_toast("Nenhum canal selecionado.");
            return;
        };
        if biblioteca::esta_inscrito(&canal_id) {
            match biblioteca::remover_inscricao(&canal_id) {
                Ok(()) => {
                    self.emitir_canal();
                    self.mostrar_toast("Inscrição removida.");
                    self.inscricoes_alteradas_impl();
                }
                Err(erro) => self.mostrar_erro("Falha ao remover inscrição", &erro),
            }
        } else {
            let nome = self
                .d
                .canal_info
                .as_ref()
                .map(|c| c.titulo.clone())
                .unwrap_or_else(|| "Canal".to_string());
            match biblioteca::adicionar_inscricao_canal(&canal_id, &nome, None) {
                Ok(_) => {
                    self.emitir_canal();
                    self.mostrar_toast("Canal inscrito.");
                    self.inscricoes_alteradas_impl();
                }
                Err(erro) => self.mostrar_erro("Falha ao inscrever", &erro),
            }
        }
    }

    pub(super) fn inscricoes_alteradas_impl(&mut self) {
        if self.cabecalho.to_string() == "Inscrições" {
            self.carregar_inscricoes_impl();
        }
    }

    pub(super) fn mostrar_playlists_canal_impl(&mut self) {
        let Some(canal_id) = self.d.canal_atual.clone() else {
            return;
        };
        self.d.geracao += 1;
        let geracao = self.d.geracao;
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.d.videos.clear();
        self.d.playlists_resultados.clear();
        self.d.canais_resultados.clear();
        self.d.modo_playlists_canal = true;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.modo_fila = false;
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.resultado_tipo = "playlists".to_string();
        self.atualizar_estado("Carregando playlists do canal…", false);
        self.emitir_itens();

        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        thread::spawn(move || {
            let resultado = youtube::playlists_do_canal_pagina(&canal_id, 25, None);
            retorno(MsgLista::ResultadosPlaylists {
                geracao,
                resultado,
                anexar: false,
                canal: true,
            });
        });
    }

    pub(super) fn mostrar_secoes_canal_impl(&mut self) {
        let Some(canal_id) = self.d.canal_atual.clone() else {
            return;
        };
        if !youtube::configurada() {
            self.mostrar_toast("A API do YouTube não está configurada.");
            return;
        }
        self.d.geracao += 1;
        let geracao = self.d.geracao;
        self.d.proxima_pagina = None;
        self.definir_tem_mais(false);
        self.d.videos.clear();
        self.d.playlists_resultados.clear();
        self.d.canais_resultados.clear();
        self.d.modo_playlists_canal = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.d.modo_fila = false;
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.resultado_tipo = "videos".to_string();
        self.atualizar_estado("Carregando seções do canal…", false);
        self.emitir_itens();

        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        thread::spawn(move || {
            let resultado = youtube::secoes_canal(&canal_id);
            retorno(MsgLista::Secoes { geracao, resultado });
        });
    }

    pub(super) fn carregar_mais_impl(&mut self) {
        if self.d.proxima_pagina.is_some() && !self.d.carregando_mais {
            self.d.carregando_mais = true;
            self.d.carregando_mais_geracao = self.d.geracao;
            if self.d.modo_playlists_canal {
                let Some(canal_id) = self.d.canal_atual.clone() else {
                    self.d.carregando_mais = false;
                    return;
                };
                let Some(pagina) = self.d.proxima_pagina.clone() else {
                    self.d.carregando_mais = false;
                    return;
                };
                let geracao = self.d.geracao;
                let retorno =
                    self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
                thread::spawn(move || {
                    let resultado =
                        youtube::playlists_do_canal_pagina(&canal_id, 25, Some(&pagina));
                    retorno(MsgLista::ResultadosPlaylists {
                        geracao,
                        resultado,
                        anexar: true,
                        canal: true,
                    });
                });
            } else {
                self.carregar_consulta_impl(true);
            }
        }
    }

    pub(super) fn alternar_barra_lateral_impl(&mut self) {
        let novo = !self.barra_recolhida;
        self.barra_recolhida = novo;
        self.barra_recolhida_changed();
        self.salvar_preferencias();
    }

    fn atualizar_estado_historico(&mut self) {
        let total = self.d.videos.len();
        let filtro = self.d.historico_filtro.trim().to_lowercase();
        let filtrados = self
            .d
            .videos
            .iter()
            .filter(|video| {
                filtro.is_empty()
                    || video.titulo.to_lowercase().contains(&filtro)
                    || video
                        .canal
                        .as_deref()
                        .is_some_and(|canal| canal.to_lowercase().contains(&filtro))
            })
            .count();
        let texto = if total == 0 {
            "O histórico está vazio.".to_string()
        } else if filtrados == 0 {
            "Nenhum vídeo do histórico corresponde ao filtro.".to_string()
        } else if filtro.is_empty() {
            if total == 1 {
                "Histórico · 1 vídeo".to_string()
            } else {
                format!("Histórico · {total} vídeos")
            }
        } else {
            format!("{filtrados} de {total} vídeos no histórico.")
        };
        self.atualizar_estado(&texto, false);
    }

    fn limpar_filtro_historico(&mut self) {
        if !self.d.historico_filtro.is_empty() {
            self.d.historico_filtro.clear();
            self.historico_limpar_seq = self.historico_limpar_seq.wrapping_add(1);
            self.historico_limpar_seq_changed();
        }
    }

    pub(super) fn filtrar_historico_impl(&mut self, texto: &str) {
        if self.cabecalho.to_string() != "Histórico" {
            return;
        }
        self.d.historico_filtro = texto.to_string();
        self.atualizar_estado_historico();
        self.emitir_itens();
    }

    pub(super) fn remover_inscricao_pagina_impl(&mut self, id: &str) {
        match biblioteca::remover_inscricao(id) {
            Ok(()) => {
                self.mostrar_toast("Inscrição removida.");
                self.inscricoes_alteradas_impl();
            }
            Err(erro) => self.mostrar_toast(&format!("Falha ao remover inscrição: {erro}")),
        }
    }

    pub(super) fn definir_filtro_ordem_impl(&mut self, valor: &str) {
        self.d.ordem_busca = valor.to_string();
        self.salvar_preferencias();
        self.emitir_filtros();
        if let Consulta::Busca(t) = self.d.consulta.clone() {
            self.carregar_busca_impl(t);
        }
    }

    pub(super) fn definir_filtro_duracao_impl(&mut self, valor: &str) {
        self.d.duracao_busca = valor.to_string();
        self.salvar_preferencias();
        self.emitir_filtros();
        if let Consulta::Busca(t) = self.d.consulta.clone() {
            self.carregar_busca_impl(t);
        }
    }

    pub(super) fn definir_filtro_ao_vivo_impl(&mut self, ativo: bool) {
        self.d.ao_vivo_busca = ativo;
        self.salvar_preferencias();
        self.emitir_filtros();
        if let Consulta::Busca(t) = self.d.consulta.clone() {
            self.carregar_busca_impl(t);
        }
    }

    pub(super) fn definir_filtro_definicao_impl(&mut self, valor: &str) {
        self.d.definicao_busca = valor.to_string();
        self.salvar_preferencias();
        self.emitir_filtros();
        self.recarregar_busca_atual_impl();
    }

    pub(super) fn definir_filtro_legenda_impl(&mut self, ativo: bool) {
        self.d.legenda_busca = ativo;
        self.salvar_preferencias();
        self.emitir_filtros();
        self.recarregar_busca_atual_impl();
    }

    pub(super) fn definir_filtro_incorporavel_impl(&mut self, ativo: bool) {
        self.d.incorporavel_busca = ativo;
        self.salvar_preferencias();
        self.emitir_filtros();
        self.recarregar_busca_atual_impl();
    }

    pub(super) fn definir_filtro_tipo_impl(&mut self, valor: &str) {
        self.d.tipo_busca = valor.to_string();
        self.emitir_filtros();
        self.recarregar_busca_atual_impl();
    }

    pub(super) fn definir_filtro_periodo_impl(&mut self, valor: &str) {
        self.d.periodo_busca = valor.to_string();
        self.salvar_preferencias();
        self.emitir_filtros();
        self.recarregar_busca_atual_impl();
    }

    pub(super) fn definir_categoria_indice_impl(&mut self, indice: i32) {
        let categoria = if indice <= 0 {
            None
        } else {
            self.d.categorias_ids.get((indice - 1) as usize).cloned()
        };
        if self.d.categoria != categoria {
            self.d.categoria = categoria;
            self.emitir_filtros();
            match self.d.consulta.clone() {
                Consulta::Tendencias => self.carregar_tendencias_impl(),
                Consulta::Busca(t) | Consulta::BuscaCanais(t) | Consulta::BuscaPlaylists(t) => {
                    self.carregar_busca_impl(t)
                }
                Consulta::CanalUploads(_) | Consulta::CanalPopulares(_) | Consulta::Playlist(_) => {
                }
            }
        }
    }

    pub(super) fn alternar_descricao_impl(&mut self) {
        self.d.descricao_expandida = !self.d.descricao_expandida;
        self.emitir_detalhes();
    }

    pub(super) fn limpar_comentarios_impl(&mut self) {
        self.d.comentarios.clear();
        self.d.respostas_comentarios.clear();
        self.d.comentarios_proxima_pagina = None;
        self.d.comentarios_mais_visivel = false;
        self.d.comentarios_mais_sensivel = true;
    }

    pub(super) fn mostrar_comentarios_impl(
        &mut self,
        comentarios: &[youtube::ComentarioVideo],
        anexar: bool,
    ) {
        if !anexar {
            self.limpar_comentarios_impl();
        }
        if comentarios.is_empty() && !anexar {
            self.d.comentarios_status = "Sem comentários públicos.".to_string();
            self.d.comentarios_status_visivel = true;
            self.emitir_comentarios();
            return;
        }
        if !comentarios.is_empty() {
            self.d.comentarios_status_visivel = false;
        }
        self.d.comentarios.extend(comentarios.iter().cloned());
        for c in comentarios {
            if let (Some(id), Some(qtd)) = (&c.id, c.respostas) {
                if qtd > 0 && !self.d.respostas_comentarios.contains_key(id) {
                    self.d.respostas_comentarios.insert(
                        id.clone(),
                        EstadoRespostas {
                            rotulo: format!(
                                "Ver {} {}",
                                qtd,
                                if qtd == 1 { "resposta" } else { "respostas" }
                            ),
                            visivel: true,
                            sensivel: true,
                            ..Default::default()
                        },
                    );
                }
            }
        }
        self.emitir_comentarios();
    }

    pub(super) fn carregar_mais_comentarios_impl(&mut self) {
        let Some(id) = self.d.video_atual.clone() else {
            return;
        };
        let Some(pagina) = self.d.comentarios_proxima_pagina.clone() else {
            return;
        };
        self.d.comentarios_mais_sensivel = false;
        self.d.comentarios_status = "Carregando mais comentários…".to_string();
        self.d.comentarios_status_visivel = true;
        self.emitir_comentarios();
        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        let ordem = self.d.comentarios_ordem.clone();
        thread::spawn(move || {
            let resultado = youtube::listar_comentarios_publicos(&id, 20, Some(&pagina), &ordem)
                .map_err(|e| e.to_string());
            retorno(MsgLista::Comentarios {
                id,
                resultado,
                anexar: true,
            });
        });
    }

    pub(super) fn definir_ordem_comentarios_impl(&mut self, ordem: &str) {
        if self.d.comentarios_ordem == ordem {
            return;
        }
        self.d.comentarios_ordem = ordem.to_string();
        let Some(id) = self.d.video_atual.clone() else {
            self.emitir_comentarios();
            return;
        };
        self.d.comentarios_proxima_pagina = None;
        self.d.comentarios_mais_visivel = false;
        self.d.comentarios_mais_sensivel = true;
        self.limpar_comentarios_impl();
        self.d.comentarios_status = "Carregando comentários…".to_string();
        self.d.comentarios_status_visivel = true;
        self.emitir_comentarios();
        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        let ordem = self.d.comentarios_ordem.clone();
        thread::spawn(move || {
            let resultado = youtube::listar_comentarios_publicos(&id, 20, None, &ordem)
                .map_err(|e| e.to_string());
            retorno(MsgLista::Comentarios {
                id,
                resultado,
                anexar: false,
            });
        });
    }

    pub(super) fn carregar_respostas_comentario_impl(&mut self, id: &str) {
        if !self.d.respostas_comentarios.contains_key(id) {
            let qtd = self
                .d
                .comentarios
                .iter()
                .find(|c| c.id.as_deref() == Some(id))
                .and_then(|c| c.respostas)
                .unwrap_or(0);
            if qtd == 0 {
                return;
            }
            self.d.respostas_comentarios.insert(
                id.to_string(),
                EstadoRespostas {
                    rotulo: format!(
                        "Ver {} {}",
                        qtd,
                        if qtd == 1 { "resposta" } else { "respostas" }
                    ),
                    visivel: true,
                    sensivel: true,
                    ..Default::default()
                },
            );
        }
        let (pagina, anexar) = {
            let Some(estado) = self.d.respostas_comentarios.get_mut(id) else {
                return;
            };
            if !estado.sensivel {
                return;
            }
            estado.sensivel = false;
            estado.rotulo = "Carregando respostas…".to_string();
            (estado.proxima.clone(), estado.proxima.is_some())
        };
        self.emitir_comentarios();
        let retorno = self.retorno(|b: &mut Backend, msg: MsgLista| b.tratar_msg_lista(msg));
        let id_thread = id.to_string();
        thread::spawn(move || {
            let resultado = youtube::listar_respostas_comentario(&id_thread, 20, pagina.as_deref())
                .map_err(|e| e.to_string());
            retorno(MsgLista::Respostas {
                id: id_thread,
                resultado,
                anexar,
            });
        });
    }
}

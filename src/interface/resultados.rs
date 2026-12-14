// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl JanelaPrincipal {
    pub(super) fn carregar_tendencias(&mut self, sender: &ComponentSender<Self>) {
        self.consulta = Consulta::Tendencias;
        self.carregar_consulta(false, sender);
    }

    pub(super) fn abrir_playlist(&mut self, lista: String, sender: &ComponentSender<Self>) {
        self.geracao += 1;
        let geracao = self.geracao;
        self.cabecalho = format!("Playlist {lista}");
        self.proxima_pagina = None;
        self.botao_mais.set_visible(false);
        self.atualizar_estado("Carregando playlist...", false);
        let sender = sender.clone();
        thread::spawn(move || {
            let resultado = youtube::itens_playlist(&lista, 50).map(|v| (v, None));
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
        if termo.contains("feeds/videos.xml") {
            match biblioteca::adicionar_inscricao(&termo) {
                Ok(()) => self.atualizar_estado(
                    "Inscrição RSS adicionada. Abra “Inscrições (RSS)” no menu.",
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
        self.consulta = Consulta::Busca(termo.clone());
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
        };
        self.atualizar_titulo_lateral();

        if !youtube::configurada() && !matches!(consulta, Consulta::Busca(_)) {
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
                    Consulta::Tendencias => "Carregando vídeos em alta no Brasil…".to_string(),
                }
            },
            false,
        );

        let sender = sender.clone();
        let ordem = self.ordem_busca.clone();
        let duracao = self.duracao_busca.clone();
        let ao_vivo = self.ao_vivo_busca;
        let regiao = self.regiao.clone();
        thread::spawn(move || {
            let resultado = match consulta {
                Consulta::Tendencias => youtube::em_alta_pagina(
                    regiao.as_str(),
                    None,
                    fonte::LIMITE_INTERFACE,
                    pagina.as_deref(),
                )
                .map(|p| (p.videos, p.proxima_pagina)),
                Consulta::Busca(termo) => {
                    // Busca usa API com paginação; fallback yt-dlp só na primeira página.
                    if youtube::configurada() {
                        let usar_filtros = ordem != "relevance" || duracao != "any" || ao_vivo;
                        let r = if usar_filtros {
                            youtube::buscar_avancado_pagina(
                                &youtube::BuscaAvancada {
                                    termo: termo.clone(),
                                    limite: fonte::LIMITE_INTERFACE,
                                    regiao: Some(regiao.clone()),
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
                            )
                            .map(|p| (p.videos, p.proxima_pagina))
                        };
                        match r {
                            Ok(v) => Ok(v),
                            Err(erro) => {
                                if pagina.is_none() && !usar_filtros {
                                    eprintln!("aviso: API do YouTube indisponível ({erro}); usando yt-dlp");
                                    ytdlp::buscar(&termo, fonte::LIMITE_INTERFACE)
                                        .map(|v| (v, None))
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

        for (indice, video) in self.videos.iter().enumerate().skip(inicio) {
            let (cartao, miniatura) = montar_cartao(video, indice, sender);
            self.miniaturas.push(miniatura);
            self.grade.attach(
                &cartao,
                (indice % COLUNAS) as i32,
                (indice / COLUNAS) as i32,
                1,
                1,
            );
        }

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

    pub(super) fn limpar_grade(&mut self) {
        while let Some(filho) = self.grade.first_child() {
            self.grade.remove(&filho);
        }
        self.miniaturas.clear();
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
        self.atualizar_titulo_lateral();
        self.revelador_video.set_vexpand(true);
        self.area_video.set_vexpand(true);
        self.filtros.set_visible(false);
        self.rolagem.set_visible(false);
        self.coluna_direita
            .set_visible(!self.janela.is_fullscreen());
        self.atualizar_lateral(sender);
    }

    /// Volta ao layout de navegação (grade de vídeos).
    pub(super) fn sair_modo_player(&mut self) {
        self.modo_player = false;
        self.revelador_video.set_vexpand(false);
        self.area_video.set_vexpand(false);
        self.filtros.set_visible(true);
        self.rolagem.set_visible(true);
        self.coluna_direita.set_visible(false);
        self.limpar_lateral();
    }

    /// Recomeça a lista lateral a partir dos vídeos já carregados.
    pub(super) fn atualizar_lateral(&self, sender: &ComponentSender<Self>) {
        self.limpar_lateral();

        let mut adicionados = 0usize;
        for video in &self.videos {
            if self.video_atual.as_deref() == Some(video.id.as_str()) {
                continue;
            }

            let cartao = montar_cartao_lateral(video, adicionados, sender);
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

    pub(super) fn limpar_lateral(&self) {
        while let Some(filho) = self.lista_lateral.first_child() {
            self.lista_lateral.remove(&filho);
        }
    }

    pub(super) fn atualizar_titulo_lateral(&self) {
        let texto = match &self.consulta {
            Consulta::Busca(_) => "Resultados",
            Consulta::Tendencias => "A seguir",
        };
        self.titulo_lateral.set_text(texto);
    }

    /// Atualiza as miniaturas no lugar depois que as imagens chegam.
    ///
    /// Antes a grade inteira era recriada a cada lote de miniaturas, o que
    /// travava a rolagem. Agora só os cartões que ainda não têm foto recebem
    /// a imagem; nada é remontado.
    pub(super) fn atualizar_miniaturas(&self, sender: &ComponentSender<Self>) {
        for (video, miniatura) in self.videos.iter().zip(self.miniaturas.iter()) {
            preencher_miniatura(miniatura, &video.id);
        }
        self.grade.queue_draw();

        if self.modo_player {
            self.atualizar_lateral(sender);
        }
    }
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl JanelaPrincipal {
    pub(super) fn alternar_tela_cheia(&self) {
        if self.janela.is_fullscreen() {
            self.janela.unfullscreen();
        } else {
            self.janela.fullscreen();
        }
    }

    /// Sincroniza topo, colunas e ícone com o estado de tela cheia da janela.
    pub(super) fn atualizar_tela_cheia(&self, sender: &ComponentSender<Self>) {
        let cheia = self.janela.is_fullscreen();
        let icone = if cheia {
            "view-restore-symbolic"
        } else {
            "view-fullscreen-symbolic"
        };
        self.barra.icone_tela_cheia.set_icon_name(Some(icone));
        self.topo.set_visible(!cheia);

        if self.modo_player {
            self.filtros.set_visible(false);
            self.rolagem.set_visible(false);
            self.coluna_direita.set_visible(!cheia);
            // Em tela cheia o vídeo precisa estar sempre visível.
            if cheia {
                self.definir_video_recolhido(false, sender);
            }
            self.revelador_video.set_vexpand(true);
            self.area_video.set_vexpand(true);
        } else {
            self.filtros.set_visible(true);
            self.rolagem.set_visible(true);
            self.coluna_direita.set_visible(false);
            self.revelador_video.set_vexpand(false);
            self.area_video.set_vexpand(false);
        }

        // Redimensionar a janela X11 filha depois da mudança de layout.
        let sender_ajuste = sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(180), move || {
            let _ = sender_ajuste.input_sender().send(Mensagem::AjustarVideo);
            let _ = sender_ajuste.input_sender().send(Mensagem::ReflowGrade);
        });
    }

    /// Prepara a barra para um vídeo recém-escolhido, antes do mpv responder.
    pub(super) fn preparar_barra(&mut self) {
        self.barra.ajustando.set(false);
        self.barra.escala.set_range(0.0, 1.0);
        self.barra.escala.set_value(0.0);
        self.barra.tempo.set_text("Carregando vídeo…");
        self.barra
            .icone_pausa
            .set_icon_name(Some("media-playback-pause-symbolic"));
        self.barra.revelador.set_reveal_child(true);
    }

    /// Grava no histórico a última posição conhecida do vídeo atual.
    pub(super) fn salvar_posicao_atual(&mut self) {
        if let (Some(id), Some((segundos, duracao))) =
            (self.video_hist_id.as_deref(), self.posicao_atual)
        {
            let _ = biblioteca::salvar_posicao_video(id, segundos, duracao);
        }
        self.ultima_gravacao_posicao = std::time::Instant::now();
    }

    /// Acompanha a posição do mpv e grava periodicamente no histórico.
    fn registrar_posicao_do_estado(&mut self, estado: &player::EstadoPlayer) {
        if estado.ocioso || estado.fim {
            return;
        }
        let Some(posicao) = estado.posicao else {
            return;
        };
        if !posicao.is_finite() || posicao < 1.0 {
            return;
        }
        let segundos = posicao as u64;
        let duracao = estado
            .duracao
            .filter(|total| total.is_finite() && *total > 0.0)
            .map(|total| total as u64);
        let mudou = self.posicao_atual != Some((segundos, duracao));
        self.posicao_atual = Some((segundos, duracao));
        let intervalo = Duration::from_secs(5);
        if mudou && (estado.pausado || self.ultima_gravacao_posicao.elapsed() >= intervalo) {
            self.salvar_posicao_atual();
        }
    }

    /// Reflete na barra o retrato enviado pelo observador do mpv.
    pub(super) fn aplicar_estado(&mut self, estado: &player::EstadoPlayer) {
        self.video_ocioso.set(estado.ocioso);
        if let Some(video) = &self.video_embutido {
            if self.revelador_video.reveals_child() {
                video.ajustar(&self.janela, &self.area_video);
                if estado.ocioso {
                    // Sem vídeo o child X11 fica transparente e mostra o
                    // desktop; esconde e deixa o fundo preto do GTK aparecer.
                    video.ocultar();
                } else {
                    video.mostrar();
                }
            }
        }

        let icone = if estado.pausado || estado.ocioso {
            "media-playback-start-symbolic"
        } else {
            "media-playback-pause-symbolic"
        };
        self.barra.icone_pausa.set_icon_name(Some(icone));

        // Enquanto o mpv resolve o vídeo (yt-dlp), ainda não há duração nem
        // posição real: mantém o aviso "Carregando vídeo…" em vez de zerar.
        let carregando = self.barra.revelador.reveals_child()
            && !estado.fim
            && estado.duracao.is_none()
            && estado.posicao.unwrap_or(0.0) <= 0.0;

        if !carregando {
            let duracao = estado.duracao.unwrap_or(0.0);
            if duracao > 0.0 && (self.barra.escala.adjustment().upper() - duracao).abs() > 0.5 {
                self.barra.escala.set_range(0.0, duracao);
            }

            let posicao = estado.posicao.unwrap_or(0.0).max(0.0);

            if !self.barra.ajustando.get() {
                let limite = self.barra.escala.adjustment().upper().max(0.0);
                self.barra.escala.set_value(posicao.min(limite));
            }

            let total = if duracao > 0.0 {
                formato::duracao(Some(duracao as u64))
            } else {
                "--:--".to_string()
            };
            self.barra.tempo.set_text(&format!(
                "{} / {total}",
                formato::duracao(Some(posicao as u64))
            ));
            self.atualizar_capitulo_ativo(posicao);
        }

        if let Some(volume) = estado.volume {
            self.volume_atual = volume;
            if volume > 0.5 {
                self.volume_antes_mudo = volume;
            }
            if (self.barra.volume.value() - volume).abs() > 0.5 {
                self.barra.volume.set_value(volume);
            }

            let icone = if volume <= 0.0 {
                "audio-volume-muted-symbolic"
            } else if volume < 50.0 {
                "audio-volume-medium-symbolic"
            } else {
                "audio-volume-high-symbolic"
            };
            self.barra.icone_volume.set_icon_name(Some(icone));
        }

        // Só mantém a barra no modo "assistindo"; depois de parar ou terminar
        // (sem próximo vídeo) ela precisa sumir junto com o player.
        if self.modo_player && (!estado.ocioso || estado.fim) {
            self.barra.revelador.set_reveal_child(true);
        }

        self.registrar_posicao_do_estado(estado);
    }

    /// Mantém o capítulo ativo visível no painel lateral.
    fn rolar_para_capitulo(&self, botao: &gtk::Button) {
        let Some(conteudo) = self.painel_assistindo.child() else {
            return;
        };
        let ponto = gtk::graphene::Point::new(0.0, 0.0);
        let Some(p) = botao.compute_point(&conteudo, &ponto) else {
            return;
        };
        let y = p.y() as f64;
        let adj = self.painel_assistindo.vadjustment();
        let topo = adj.value();
        let altura_visivel = adj.page_size();
        let fundo_visivel = topo + altura_visivel;
        let altura_botao = botao.height() as f64;
        let margem = 8.0;
        if y < topo + margem {
            adj.set_value((y - margem).max(adj.lower()));
        } else if y + altura_botao > fundo_visivel - margem {
            let alvo = y + altura_botao - altura_visivel + margem;
            let maximo = (adj.upper() - adj.page_size()).max(adj.lower());
            adj.set_value(alvo.min(maximo));
        }
    }

    /// Destaca o capítulo correspondente à posição atual, sem trabalho extra
    /// quando o capítulo não mudou.
    fn atualizar_capitulo_ativo(&mut self, posicao: f64) {
        if self.capitulos.is_empty() {
            return;
        }
        let mut indice: Option<usize> = None;
        for (i, (inicio, _)) in self.capitulos.iter().enumerate() {
            if posicao + 0.25 >= *inicio {
                indice = Some(i);
            } else {
                break;
            }
        }
        if indice == self.capitulo_ativo_indice {
            return;
        }
        self.capitulo_ativo_indice = indice;
        if let Some(i) = indice {
            if let Some((_, titulo)) = self.capitulos.get(i) {
                self.barra.tempo.set_tooltip_text(Some(titulo));
            }
        } else {
            self.barra.tempo.set_tooltip_text(None);
        }

        // Primeiro filho é o título "Capítulos".
        let mut filho = self
            .capitulos_box
            .first_child()
            .and_then(|w| w.next_sibling());
        let mut i: usize = 0;
        while let Some(widget) = filho {
            let proximo = widget.next_sibling();
            if let Some(botao) = widget.downcast_ref::<gtk::Button>() {
                if Some(i) == indice {
                    botao.add_css_class("capitulo-ativo");
                    self.rolar_para_capitulo(botao);
                } else {
                    botao.remove_css_class("capitulo-ativo");
                }
                i += 1;
            }
            filho = proximo;
        }
    }

    pub(super) fn salvar_preferencias(&self) {
        let _ = biblioteca::salvar_preferencias(&biblioteca::Preferencias {
            volume: Some(self.volume_atual),
            sponsorblock: Some(self.sponsorblock_ativo),
            regiao: Some(self.regiao.clone()),
            idioma: Some(self.idioma.clone()),
            autoplay: Some(self.autoplay_ativo),
            qualidade: Some(self.qualidade.clone()),
            velocidade: Some(self.velocidade),
            repetir: Some(self.repetir),
            barra_lateral_recolhida: Some(self.barra_lateral_recolhida),
            pulo_segundos: Some(self.pulo_segundos),
            ordem_busca: Some(self.ordem_busca.clone()),
            duracao_busca: Some(self.duracao_busca.clone()),
            ao_vivo_busca: Some(self.ao_vivo_busca),
            definicao_busca: Some(self.definicao_busca.clone()),
            legenda_busca: Some(self.legenda_busca),
            incorporavel_busca: Some(self.incorporavel_busca),
            periodo_busca: Some(self.periodo_busca.clone()),
            legendas: Some(self.legendas_ativo),
            legenda_idioma: self.legenda_idioma.clone(),
        });
    }

    /// Inicia (em segundo plano) o download/aplicação das legendas do vídeo
    /// atual, se a preferência estiver ativa e houver URL carregada.
    pub(super) fn iniciar_carregamento_legendas(&mut self, sender: &ComponentSender<Self>) {
        self.geracao_legendas = self.geracao_legendas.wrapping_add(1);
        let geracao = self.geracao_legendas;

        if !self.legendas_ativo {
            return;
        }
        let Some(url) = self.url_atual.clone() else {
            return;
        };

        let idioma = self.legenda_idioma.clone();
        let sender_leg = sender.clone();
        thread::spawn(move || {
            let resultado = ytdlp::preparar_legendas(&url, idioma.as_deref());
            let _ = sender_leg
                .input_sender()
                .send(Mensagem::LegendasCarregadas { geracao, resultado });
        });
    }

    /// Invalida carregamentos pendentes ao parar/fechar o vídeo atual.
    pub(super) fn limpar_estado_legendas(&mut self) {
        self.url_atual = None;
        self.geracao_legendas = self.geracao_legendas.wrapping_add(1);
        self.geracao_lista_legendas = self.geracao_lista_legendas.wrapping_add(1);
    }

    pub(super) fn aplicar_estado_barra_lateral(&self) {
        for rotulo in &self.rotulos_laterais {
            rotulo.set_visible(!self.barra_lateral_recolhida);
        }
        if self.barra_lateral_recolhida {
            self.barra_lateral.add_css_class("recolhida");
        } else {
            self.barra_lateral.remove_css_class("recolhida");
        }
    }

    pub(super) fn definir_nav_ativo(&self, ativo: Option<&str>) {
        for (nome, botao) in [
            ("inicio", &self.nav_inicio),
            ("inscricoes", &self.nav_inscricoes),
            ("fila", &self.nav_fila),
            ("historico", &self.nav_historico),
        ] {
            if Some(nome) == ativo {
                botao.add_css_class("lateral-ativo");
            } else {
                botao.remove_css_class("lateral-ativo");
            }
        }
    }

    pub(super) fn executar_controle<F>(&self, sender: &ComponentSender<Self>, acao: F)
    where
        F: FnOnce() -> Result<(), Erro> + Send + 'static,
    {
        let sender = sender.clone();
        thread::spawn(move || {
            let resultado = acao();
            let _ = sender.input_sender().send(Mensagem::Controle(resultado));
        });
    }

    pub(super) fn verificar_sponsorblock(
        &mut self,
        estado: &player::EstadoPlayer,
        sender: &ComponentSender<Self>,
    ) {
        if !self.sponsorblock_ativo || self.segmentos.is_empty() {
            return;
        }

        let Some(posicao) = estado.posicao else {
            return;
        };

        if estado.pausado || estado.ocioso {
            return;
        }

        let Some((destino, segmento)) = sponsorblock::salto_para(posicao, &self.segmentos) else {
            return;
        };

        if self
            .ultimo_salto
            .is_some_and(|ultimo| (ultimo - destino).abs() < 1.0)
        {
            return;
        }

        self.ultimo_salto = Some(destino);
        let categoria = segmento.categoria.clone();
        self.atualizar_estado(
            &format!("SponsorBlock: pulando trecho ({categoria})…"),
            false,
        );

        self.executar_controle(sender, move || player::ir_para(destino));
    }

    pub(super) fn preparar_video_embutido(&mut self) -> Option<u64> {
        self.revelador_video.set_reveal_child(true);

        if let Some(video) = &self.video_embutido {
            video.ocultar();
            video.ajustar(&self.janela, &self.area_video);
            return Some(video.id());
        }

        match crate::embutido::JanelaVideo::criar(&self.janela, &self.area_video) {
            Some(video) => {
                let wid = video.id();
                self.video_embutido = Some(video);
                Some(wid)
            }
            None => {
                // Sem embed X11 disponível: cai para janela externa do mpv.
                self.atualizar_estado("Embed indisponível; usando janela externa do mpv.", false);
                self.revelador_video.set_reveal_child(false);
                None
            }
        }
    }
}

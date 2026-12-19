// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

#[allow(dead_code, clippy::large_enum_variant)]
enum MsgVideo {
    Detalhes {
        id: String,
        video: Option<VideoResumo>,
    },
    Comentarios {
        id: String,
        resultado: Result<youtube::PaginaComentarios, String>,
        anexar: bool,
    },
    SponsorBlock {
        video_id: String,
        segmentos: Vec<sponsorblock::Segmento>,
    },
    Reproducao {
        titulo: String,
        resultado: Result<(), Erro>,
    },
    LegendasCarregadas {
        geracao: u64,
        resultado: Result<ytdlp::ResultadoLegendas, Erro>,
    },
    LegendasAplicadas {
        geracao: u64,
        rotulo: String,
        resultado: Result<(), Erro>,
    },
}

/// Worker serializado para aplicar `panscan` no mpv sem bloquear a UI.
///
/// Mantém a ordem dos pedidos e ignora falhas (o mpv pode ainda não estar
/// pronto quando o estado muda).
fn iniciar_worker_panscan() -> std::sync::mpsc::Sender<bool> {
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    thread::spawn(move || {
        let mut ultimo_aplicado: Option<bool> = None;
        for ativo in rx {
            if ultimo_aplicado == Some(ativo) {
                continue;
            }
            if player::definir_panscan(ativo).is_ok() {
                ultimo_aplicado = Some(ativo);
            }
        }
    });
    tx
}

impl Backend {
    // --- wrappers qt_method ---
    pub(super) fn iniciar(&mut self) {
        self.iniciar_impl();
    }
    pub(super) fn carregar_tendencias(&mut self) {
        self.carregar_tendencias_impl();
    }
    pub(super) fn carregar_mais(&mut self) {
        self.carregar_mais_impl();
    }
    pub(super) fn alternar_barra_lateral(&mut self) {
        self.alternar_barra_lateral_impl();
    }
    pub(super) fn abrir_video(&mut self, url: QString, titulo: QString, canal: QString) {
        let canal = canal.to_string();
        let canal = if canal.trim().is_empty() {
            None
        } else {
            Some(canal)
        };
        self.abrir_video_impl(url.to_string(), titulo.to_string(), canal);
    }
    pub(super) fn voltar_ao_player(&mut self) {
        self.voltar_ao_player_impl();
    }
    pub(super) fn abrir_canal(&mut self, canal_id: QString) {
        self.abrir_canal_impl(canal_id.to_string());
    }
    pub(super) fn abrir_playlist(&mut self, lista: QString) {
        self.abrir_playlist_impl(lista.to_string());
    }
    pub(super) fn abrir_canal_atual(&mut self) {
        if let Some(id) = self.d.canal_atual.clone() {
            self.abrir_canal_impl(id);
        } else {
            self.mostrar_toast("Canal do vídeo atual indisponível.");
        }
    }
    pub(super) fn mostrar_uploads_canal(&mut self) {
        self.mostrar_uploads_canal_impl();
    }
    pub(super) fn mostrar_populares_canal(&mut self) {
        self.mostrar_populares_canal_impl();
    }
    pub(super) fn mostrar_playlists_canal(&mut self) {
        self.mostrar_playlists_canal_impl();
    }
    pub(super) fn mostrar_secoes_canal(&mut self) {
        self.mostrar_secoes_canal_impl();
    }
    pub(super) fn inscrever_canal_atual(&mut self) {
        self.inscrever_canal_atual_impl();
    }
    pub(super) fn recomecar_video(&mut self) {
        self.recomecar_video_impl();
    }
    pub(super) fn alternar_pausa(&mut self) {
        self.executar_controle(|| player::alternar_pausa().map(|_| ()));
    }
    pub(super) fn alternar_mudo(&mut self) {
        let novo = if self.d.volume_atual > 0.5 {
            self.d.volume_antes_mudo = self.d.volume_atual;
            0.0
        } else {
            if self.d.volume_antes_mudo <= 0.5 {
                self.d.volume_antes_mudo = 100.0;
            }
            self.d.volume_antes_mudo
        };
        self.d.volume_atual = novo;
        self.salvar_preferencias();
        self.emitir_player();
        self.executar_controle(move || player::definir_volume(novo.round() as u32));
    }
    pub(super) fn definir_autoplay(&mut self, ativo: bool) {
        self.d.autoplay_ativo = ativo;
        self.salvar_preferencias();
        self.emitir_player();
        self.mostrar_toast(if ativo {
            "Reprodução automática ativada."
        } else {
            "Reprodução automática desativada."
        });
    }
    pub(super) fn definir_legendas(&mut self, ativo: bool) {
        if self.d.legendas_ativo == ativo {
            return;
        }
        self.d.legendas_ativo = ativo;
        self.salvar_preferencias();
        self.emitir_player();
        if ativo {
            self.mostrar_toast("Legendas ativadas.");
            self.iniciar_carregamento_legendas_impl();
        } else {
            self.d.geracao_legendas = self.d.geracao_legendas.wrapping_add(1);
            if player::mpv_ativo() {
                self.executar_controle(|| player::definir_legendas_visiveis(false));
            }
            self.mostrar_toast("Legendas desativadas.");
        }
    }
    pub(super) fn abrir_dialogo_legendas(&mut self) {
        self.abrir_dialogo_legendas_impl();
    }
    pub(super) fn definir_idioma_legenda(&mut self, codigo: QString) {
        self.definir_idioma_legenda_impl(codigo.to_string());
    }
    pub(super) fn rolar_comentarios(&mut self, _valor: f64) { /* QML handles scroll collapse visually; backend keeps state simple */
    }
    pub(super) fn definir_cursor_oculto(&mut self, oculto: bool) {
        if let Some(video) = &self.d.video_embutido {
            video.definir_cursor_oculto(oculto);
        }
    }

    pub(super) fn alternar_video(&mut self) {
        self.definir_recolhido_estado(!self.video_recolhido);
        self.emitir_player();
        self.ajustar_video_embutido();
        self.sincronizar_panscan();
    }
    pub(super) fn iniciar_ajuste_barra(&mut self) {
        self.d.ajustando_barra = true;
    }
    pub(super) fn finalizar_ajuste_barra(&mut self, segundos: f64) {
        self.d.ajustando_barra = false;
        self.executar_controle(move || player::ir_para(segundos));
    }
    pub(super) fn ajustar_volume(&mut self, delta: f64) {
        let novo = (self.d.volume_atual + delta).clamp(0.0, 130.0);
        self.d.volume_atual = novo;
        self.salvar_preferencias();
        self.emitir_player();
        self.executar_controle(move || player::definir_volume(novo.round() as u32));
    }
    pub(super) fn definir_volume(&mut self, valor: f64) {
        let valor = valor.clamp(0.0, 130.0);
        self.d.volume_atual = valor;
        self.salvar_preferencias();
        self.emitir_player();
        if player::mpv_ativo() {
            self.executar_controle(move || player::definir_volume(valor.round() as u32));
        }
    }
    pub(super) fn mover(&mut self, segundos: f64) {
        self.executar_controle(move || player::mover(segundos));
    }
    pub(super) fn buscar_relativo(&mut self, segundos: f64) {
        self.executar_controle(move || player::buscar_relativo(segundos));
    }
    pub(super) fn pular_atras(&mut self) {
        if self.d.ultimo_pulo_em.elapsed() < Duration::from_millis(180) {
            return;
        }
        self.d.ultimo_pulo_em = Instant::now();
        let pulo = -(self.d.pulo_segundos as f64);
        self.executar_controle(move || player::buscar_relativo(pulo));
    }
    pub(super) fn pular_frente(&mut self) {
        if self.d.ultimo_pulo_em.elapsed() < Duration::from_millis(180) {
            return;
        }
        self.d.ultimo_pulo_em = Instant::now();
        let pulo = self.d.pulo_segundos as f64;
        self.executar_controle(move || player::buscar_relativo(pulo));
    }
    pub(super) fn ir_para(&mut self, segundos: f64) {
        self.d.ajustando_barra = false;
        self.executar_controle(move || player::ir_para(segundos));
    }
    pub(super) fn ir_para_capitulo(&mut self, segundos: f64) {
        self.d.ajustando_barra = false;
        self.executar_controle(move || player::ir_para(segundos));
    }
    pub(super) fn definir_pulo_segundos(&mut self, segundos: i32) {
        self.d.pulo_segundos = match segundos {
            10 => 10,
            15 => 15,
            30 => 30,
            _ => 5,
        };
        self.salvar_preferencias();
        self.emitir_player();
        self.mostrar_toast(&format!("Pulo: {} s", self.d.pulo_segundos));
    }
    pub(super) fn parar(&mut self) {
        self.parar_impl();
    }
    pub(super) fn definir_qualidade(&mut self, qualidade: QString) {
        let qualidade = normalizar_qualidade(&qualidade.to_string()).to_string();
        if self.d.qualidade != qualidade {
            self.d.qualidade = qualidade.clone();
            self.salvar_preferencias();
        }
        self.emitir_player();
        self.atualizar_estado(
            &format!(
                "Qualidade: {} (aplicada ao próximo vídeo).",
                rotulo_qualidade(&qualidade)
            ),
            false,
        );
    }
    pub(super) fn definir_velocidade(&mut self, velocidade: f64) {
        let velocidade = velocidade.clamp(0.25, 3.0);
        self.d.velocidade = velocidade;
        self.salvar_preferencias();
        self.emitir_player();
        if player::mpv_ativo() {
            self.executar_controle(move || player::definir_velocidade(velocidade));
        }
        self.atualizar_estado(
            &format!("Velocidade: {}.", rotulo_velocidade(velocidade)),
            false,
        );
    }
    pub(super) fn alternar_repeticao(&mut self, ativa: bool) {
        self.d.repetir = ativa;
        self.salvar_preferencias();
        self.emitir_player();
        if player::mpv_ativo() {
            self.executar_controle(move || player::definir_repeticao(ativa));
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
    pub(super) fn alternar_sponsorblock(&mut self) {
        self.d.sponsorblock_ativo = !self.d.sponsorblock_ativo;
        self.salvar_preferencias();
        self.emitir_player();
        self.mostrar_toast(if self.d.sponsorblock_ativo {
            "SponsorBlock ativado."
        } else {
            "SponsorBlock desativado."
        });
    }
    pub(super) fn alternar_tela_cheia(&mut self) {
        self.tela_cheia = !self.tela_cheia;
        self.tela_cheia_changed();
        if self.tela_cheia {
            self.definir_recolhido_estado(false);
        }
        self.emitir_player();
        self.sincronizar_panscan();
    }
    pub(super) fn sincronizar_tela_cheia(&mut self, cheia: bool) {
        if self.tela_cheia != cheia {
            self.tela_cheia = cheia;
            self.tela_cheia_changed();
            if cheia {
                self.definir_recolhido_estado(false);
            }
            self.emitir_player();
            self.sincronizar_panscan();
        }
    }
    pub(super) fn definir_geometria_video(
        &mut self,
        x: f64,
        y: f64,
        largura: f64,
        altura: f64,
        escala: f64,
    ) {
        self.d.geometria_video = Some(GeometriaVideo {
            x,
            y,
            largura,
            altura,
            escala: if escala > 0.0 { escala } else { 1.0 },
        });
        self.ajustar_video_embutido();
        self.sincronizar_panscan();
    }

    // list/queue/history wrappers
    pub(super) fn mostrar_fila(&mut self) {
        self.mostrar_fila_impl();
    }
    pub(super) fn adicionar_fila(&mut self, id: QString) {
        let id = id.to_string();
        if let Some(video) = self
            .d
            .videos
            .iter()
            .chain(self.d.fila_manual.iter())
            .find(|v| v.id == id)
            .cloned()
        {
            self.adicionar_video_fila(video);
        }
    }
    pub(super) fn enfileirar_atual(&mut self) {
        if let Some(video) = self.d.video_atual_resumo.clone() {
            self.adicionar_video_fila(video);
        } else {
            self.mostrar_toast("Nenhum vídeo em reprodução para enfileirar.");
        }
    }
    pub(super) fn remover_fila(&mut self, id: QString) {
        let id = id.to_string();
        if biblioteca::fila_remover(&mut self.d.fila_manual, &id) {
            self.salvar_fila_manual_impl();
            self.mostrar_toast("Removido de Assistir depois.");
            if self.d.modo_fila {
                self.renderizar_fila_impl();
            }
        }
    }
    pub(super) fn mover_fila(&mut self, id: QString, para_cima: bool) {
        let id = id.to_string();
        if biblioteca::fila_mover(&mut self.d.fila_manual, &id, para_cima) {
            self.salvar_fila_manual_impl();
            if self.d.modo_fila {
                self.renderizar_fila_impl();
            }
        }
    }
    pub(super) fn limpar_fila(&mut self) {
        if !self.d.fila_manual.is_empty() {
            self.d.fila_manual.clear();
            self.salvar_fila_manual_impl();
            self.mostrar_toast("Fila limpa.");
            if self.d.modo_fila {
                self.renderizar_fila_impl();
            }
        }
    }
    pub(super) fn mostrar_historico(&mut self) {
        self.mostrar_historico_impl();
    }
    pub(super) fn filtrar_historico(&mut self, texto: QString) {
        self.filtrar_historico_impl(&texto.to_string());
    }
    pub(super) fn remover_do_historico(&mut self, id: QString) {
        self.remover_do_historico_impl(&id.to_string());
    }
    pub(super) fn abrir_limpar_historico(&mut self) {
        self.abrir_limpar_historico_impl();
    }
    pub(super) fn confirmar_limpar_historico(&mut self) {
        self.confirmar_limpar_historico_impl();
    }
    pub(super) fn mostrar_inscricoes(&mut self) {
        self.carregar_inscricoes_impl();
    }
    pub(super) fn mostrar_videos_inscricoes(&mut self) {
        self.mostrar_videos_inscricoes_impl();
    }
    pub(super) fn mostrar_feed_inscricao(
        &mut self,
        nome: QString,
        feed: QString,
        canal_id: QString,
    ) {
        self.mostrar_feed_inscricao_impl(nome.to_string(), feed.to_string(), canal_id.to_string());
    }
    pub(super) fn remover_inscricao_pagina(&mut self, id: QString) {
        self.remover_inscricao_pagina_impl(&id.to_string());
    }
    pub(super) fn abrir_gerenciar_inscricoes(&mut self) {
        self.abrir_gerenciar_inscricoes_impl();
    }
    pub(super) fn definir_filtro_ordem(&mut self, valor: QString) {
        self.definir_filtro_ordem_impl(&valor.to_string());
    }
    pub(super) fn definir_filtro_duracao(&mut self, valor: QString) {
        self.definir_filtro_duracao_impl(&valor.to_string());
    }
    pub(super) fn definir_filtro_ao_vivo(&mut self, ativo: bool) {
        self.definir_filtro_ao_vivo_impl(ativo);
    }
    pub(super) fn definir_filtro_definicao(&mut self, valor: QString) {
        self.definir_filtro_definicao_impl(&valor.to_string());
    }
    pub(super) fn definir_filtro_legenda(&mut self, ativo: bool) {
        self.definir_filtro_legenda_impl(ativo);
    }
    pub(super) fn definir_filtro_incorporavel(&mut self, ativo: bool) {
        self.definir_filtro_incorporavel_impl(ativo);
    }
    pub(super) fn definir_filtro_tipo(&mut self, valor: QString) {
        self.definir_filtro_tipo_impl(&valor.to_string());
    }
    pub(super) fn definir_filtro_periodo(&mut self, valor: QString) {
        self.definir_filtro_periodo_impl(&valor.to_string());
    }
    pub(super) fn definir_categoria_indice(&mut self, indice: i32) {
        self.definir_categoria_indice_impl(indice);
    }
    pub(super) fn tocar_fila(&mut self) {
        if let Some(proximo) = self.retirar_proximo_da_fila() {
            self.abrir_video_impl(proximo.url, proximo.titulo, proximo.canal);
        } else {
            self.atualizar_estado("Fila vazia.", false);
            self.mostrar_toast("A fila está vazia.");
        }
    }
    pub(super) fn alternar_descricao(&mut self) {
        self.alternar_descricao_impl();
    }
    pub(super) fn carregar_mais_comentarios(&mut self) {
        self.carregar_mais_comentarios_impl();
    }
    pub(super) fn definir_ordem_comentarios(&mut self, ordem: QString) {
        self.definir_ordem_comentarios_impl(&ordem.to_string());
    }
    pub(super) fn carregar_respostas_comentario(&mut self, id: QString) {
        self.carregar_respostas_comentario_impl(&id.to_string());
    }
    pub(super) fn abrir_configuracoes(&mut self) {
        self.abrir_configuracoes_impl();
    }
    pub(super) fn salvar_regiao_idioma(&mut self, regiao: QString, idioma: QString) {
        self.salvar_regiao_idioma_impl(regiao.to_string(), idioma.to_string());
    }
    pub(super) fn abrir_pasta_config(&mut self) {
        self.abrir_pasta_config_impl();
    }
    pub(super) fn abrir_pasta_download(&mut self) {
        self.abrir_pasta_download_impl();
    }
    pub(super) fn abrir_uso_api(&mut self) {
        self.abrir_uso_api_impl();
    }
    pub(super) fn abrir_diagnostico(&mut self) {
        self.abrir_diagnostico_impl();
    }
    pub(super) fn copiar_diagnostico(&mut self) {
        self.copiar_diagnostico_impl();
    }
    pub(super) fn abrir_como_atualizar(&mut self) {
        self.abrir_como_atualizar_impl();
    }
    pub(super) fn abrir_sobre(&mut self) {
        self.abrir_sobre_impl();
    }
    pub(super) fn abrir_atalhos(&mut self) {
        self.abrir_atalhos_impl();
    }
    pub(super) fn fechar_dialogo(&mut self) {
        self.fechar_dialogo_impl();
    }
    pub(super) fn abrir_download_atual(&mut self) {
        self.abrir_download_atual_impl();
    }
    pub(super) fn definir_download_modo(&mut self, modo: QString) {
        self.definir_download_modo_impl(&modo.to_string());
    }
    pub(super) fn definir_download_qualidade(&mut self, qualidade: QString) {
        self.definir_download_qualidade_impl(&qualidade.to_string());
    }
    pub(super) fn definir_download_destino(&mut self, destino: QString) {
        self.definir_download_destino_impl(&destino.to_string());
    }
    pub(super) fn iniciar_download(&mut self) {
        self.iniciar_download_impl();
    }
    pub(super) fn cancelar_download(&mut self) {
        self.cancelar_download_impl();
    }
    pub(super) fn adicionar_inscricao_dialogo(&mut self, url: QString) {
        self.adicionar_inscricao_dialogo_impl(&url.to_string());
    }
    pub(super) fn remover_inscricao_dialogo(&mut self, id: QString) {
        self.remover_inscricao_dialogo_impl(&id.to_string());
    }
    pub(super) fn retomar_continuar(&mut self) {
        self.retomar_continuar_impl();
    }
    pub(super) fn retomar_inicio(&mut self) {
        self.retomar_inicio_impl();
    }
    pub(super) fn abrir_log_mpv(&mut self) {
        self.abrir_log_mpv_impl();
    }
    pub(super) fn sair(&mut self) {
        self.sair_impl();
    }
    pub(super) fn caminho_miniatura(&self, id: QString) -> QString {
        QString::from(self.caminho_miniatura_impl(&id.to_string()).as_str())
    }

    // --- player internals ---
    pub(super) fn abrir_video_impl(&mut self, url: String, titulo: String, canal: Option<String>) {
        let id = self
            .d
            .videos
            .iter()
            .chain(self.d.fila_manual.iter())
            .find(|v| v.url == url)
            .map(|v| v.id.clone())
            .or_else(|| sponsorblock::id_de_url(&url))
            .unwrap_or_else(|| url.clone());
        if let Some(posicao) = biblioteca::posicao_video(&id) {
            self.salvar_posicao_atual();
            self.d.retomar_pendente = Some(RetomarPendente {
                url,
                titulo,
                canal,
                segundos: posicao.segundos,
            });
            self.abrir_dialogo("retomar");
            return;
        }
        self.iniciar_video_impl(url, titulo, canal, None, 0);
    }

    pub(super) fn iniciar_video_impl(
        &mut self,
        url: String,
        titulo: String,
        canal: Option<String>,
        inicio: Option<f64>,
        tentativa: u8,
    ) {
        let retry = tentativa > 0;
        self.d.tentativas_reproducao = tentativa;
        if !retry {
            self.salvar_posicao_atual();
        }
        self.preparar_barra_impl();
        self.atualizar_estado(
            &if retry {
                format!("Tentando novamente: {titulo}")
            } else {
                format!("Abrindo no mpv: {titulo}")
            },
            false,
        );
        self.d.segmentos.clear();
        self.d.ultimo_salto = None;
        self.d.video_atual = sponsorblock::id_de_url(&url);
        self.d.url_atual = Some(url.clone());
        let video_encontrado = self
            .d
            .videos
            .iter()
            .chain(self.d.fila_manual.iter())
            .find(|v| v.url == url)
            .cloned();
        self.d.canal_atual = video_encontrado.as_ref().and_then(|v| v.canal_id.clone());
        let video_hist = video_encontrado.unwrap_or(VideoResumo {
            id: self.d.video_atual.clone().unwrap_or_else(|| url.clone()),
            titulo: titulo.clone(),
            canal: canal.clone(),
            canal_id: self.d.canal_atual.clone(),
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
        self.d.video_atual_resumo = Some(video_hist.clone());
        if inicio.is_none() && !retry {
            let _ = biblioteca::limpar_posicao_video(&video_hist.id);
        }
        let _ = biblioteca::registrar_historico(&video_hist);
        self.d.video_hist_id = Some(video_hist.id.clone());
        if !retry && biblioteca::fila_remover(&mut self.d.fila_manual, &video_hist.id) {
            self.salvar_fila_manual_impl();
            if self.d.modo_fila {
                self.renderizar_fila_impl();
            }
        }
        self.d.posicao_atual =
            inicio.map(|segundos| (segundos.max(0.0) as u64, video_hist.duracao_segundos));
        self.d.ultima_gravacao_posicao = Instant::now();
        if retry {
            self.mostrar_toast("Falha transitória (403). Tentando novamente…");
        } else if let Some(segundos) = inicio {
            self.mostrar_toast(&format!(
                "Continuando de {}.",
                formato::duracao(Some(segundos.max(0.0) as u64))
            ));
        }

        if let Some(id) = self.d.video_atual.clone() {
            let retorno = self.retorno(
                |b: &mut Backend, (video_id, segmentos): (String, Vec<sponsorblock::Segmento>)| {
                    if b.d.video_atual.as_deref() == Some(video_id.as_str()) {
                        let total = segmentos.len();
                        b.d.segmentos = segmentos;
                        if total > 0 {
                            let estado = if b.d.sponsorblock_ativo {
                                "ativo"
                            } else {
                                "desativado"
                            };
                            b.atualizar_estado(
                                &format!(
                                    "SponsorBlock: {total} trecho(s) encontrado(s) ({estado})."
                                ),
                                false,
                            );
                        }
                    }
                },
            );
            thread::spawn(move || {
                let segmentos = sponsorblock::buscar_segmentos(&id).unwrap_or_default();
                retorno((id, segmentos));
            });
        }

        if let Some(pos) = self.d.videos.iter().position(|v| v.url == url) {
            self.d.fila = self.d.videos.iter().skip(pos + 1).cloned().collect();
        }
        self.preparar_painel_assistindo(&video_hist);
        let wid = self.preparar_video_embutido();
        self.entrar_modo_player();
        self.iniciar_carregamento_legendas_impl();

        if let Some(id) = self.d.video_atual.clone() {
            let id_det = id.clone();
            let retorno = self.retorno(|b: &mut Backend, msg: MsgVideo| b.tratar_msg_video(msg));
            thread::spawn(move || {
                let video = youtube::detalhes(std::slice::from_ref(&id_det))
                    .ok()
                    .and_then(|mut v| v.pop());
                retorno(MsgVideo::Detalhes { id: id_det, video });
            });
            let id_com = id.clone();
            let retorno2 = self.retorno(|b: &mut Backend, msg: MsgVideo| b.tratar_msg_video(msg));
            let ordem = self.d.comentarios_ordem.clone();
            thread::spawn(move || {
                let resultado = youtube::listar_comentarios_publicos(&id_com, 20, None, &ordem)
                    .map_err(|e| e.to_string());
                retorno2(MsgVideo::Comentarios {
                    id: id_com,
                    resultado,
                    anexar: false,
                });
            });
        }

        self.agendar(250, |b| b.ajustar_video_embutido());

        let retorno = self.retorno(|b: &mut Backend, msg: MsgVideo| b.tratar_msg_video(msg));
        let titulo_thread = titulo.clone();
        thread::spawn(move || {
            let resultado = match wid {
                Some(wid) => player::tocar_embutido_com_inicio(&url, wid, inicio),
                None => player::tocar_com_inicio(&url, inicio),
            };
            retorno(MsgVideo::Reproducao {
                titulo: titulo_thread,
                resultado,
            });
        });
    }

    fn tratar_msg_video(&mut self, msg: MsgVideo) {
        match msg {
            MsgVideo::Detalhes { id, video } => {
                if self.d.video_atual.as_deref() != Some(id.as_str()) {
                    return;
                }
                if let Some(video) = video {
                    self.aplicar_detalhes_video_impl(&video);
                }
            }
            MsgVideo::Comentarios {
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
            MsgVideo::SponsorBlock {
                video_id,
                segmentos,
            } => {
                if self.d.video_atual.as_deref() == Some(video_id.as_str()) {
                    let total = segmentos.len();
                    self.d.segmentos = segmentos;
                    if total > 0 {
                        let estado = if self.d.sponsorblock_ativo {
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
            MsgVideo::Reproducao { titulo, resultado } => match resultado {
                Ok(()) => {
                    self.atualizar_estado(&format!("Tocando no mpv: {titulo}"), false);
                    // O mpv pode ter sido (re)criado agora: reaplica o panscan
                    // mesmo que o estado desejado não tenha mudado.
                    self.d.panscan_pedido = None;
                    self.sincronizar_panscan();
                }
                Err(erro) => {
                    self.mostrar_erro("Falha ao tocar", &erro);
                    self.d.video_hist_id = None;
                    self.d.video_atual_resumo = None;
                    self.d.posicao_atual = None;
                    if let Some(video) = &self.d.video_embutido {
                        video.ocultar();
                    }
                    self.definir_barra_visivel_estado(false);
                    self.limpar_estado_legendas();
                    self.sair_modo_player();
                }
            },
            MsgVideo::LegendasCarregadas { geracao, resultado } => {
                if geracao != self.d.geracao_legendas {
                    return;
                }
                match resultado {
                    Ok(resultado) if resultado.arquivos.is_empty() => {
                        self.mostrar_toast("Nenhuma legenda disponível para este vídeo.");
                    }
                    Ok(resultado) => {
                        let arquivos = resultado.arquivos;
                        let rotulo = resultado.rotulo;
                        let retorno =
                            self.retorno(|b: &mut Backend, msg: MsgVideo| b.tratar_msg_video(msg));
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
                            retorno(MsgVideo::LegendasAplicadas {
                                geracao,
                                rotulo,
                                resultado,
                            });
                        });
                    }
                    Err(erro) => {
                        let mut texto = format!("Falha ao carregar legendas: {erro}");
                        if let Some(dica) = ytdlp::dica_para_erro(&erro) {
                            texto.push(' ');
                            texto.push_str(dica);
                        }
                        eprintln!("{texto}");
                        self.mostrar_toast(&texto);
                    }
                }
            }
            MsgVideo::LegendasAplicadas {
                geracao,
                rotulo,
                resultado,
            } => {
                if geracao != self.d.geracao_legendas {
                    return;
                }
                match resultado {
                    Ok(()) => self.mostrar_toast(&format!("Legendas: {rotulo}.")),
                    Err(erro) => {
                        let mut texto = format!("Falha ao aplicar legendas: {erro}");
                        if let Some(dica) = ytdlp::dica_para_erro(&erro) {
                            texto.push(' ');
                            texto.push_str(dica);
                        }
                        eprintln!("{texto}");
                        self.mostrar_toast(&texto);
                    }
                }
            }
        }
    }

    fn preparar_barra_impl(&mut self) {
        self.d.ajustando_barra = false;
        self.d.posicao = 0.0;
        self.d.duracao = None;
        self.d.tempo_texto = "Carregando vídeo…".to_string();
        self.d.pausado = false;
        self.d.carregando_video = true;
        self.definir_barra_visivel_estado(true);
        self.emitir_player();
    }

    pub(super) fn receber_evento_player(&mut self, evento: EventoPlayer) {
        match evento {
            EventoPlayer::Estado(estado) => {
                self.aplicar_estado(&estado);
                self.verificar_sponsorblock(&estado);
            }
            EventoPlayer::AtividadeMouse => {
                self.mouse_ativo_seq = self.mouse_ativo_seq.wrapping_add(1);
                self.mouse_ativo_seq_changed();
            }
            EventoPlayer::Fim => {
                if let Some(id) = self.d.video_hist_id.take() {
                    let _ = biblioteca::limpar_posicao_video(&id);
                }
                self.d.video_atual_resumo = None;
                self.d.posicao_atual = None;
                self.d.pausado = true;
                self.d.carregando_video = false;
                self.emitir_player();

                let proximo = if self.d.autoplay_ativo {
                    self.retirar_proximo_da_fila()
                } else {
                    None
                };
                if let Some(proximo) = proximo {
                    self.abrir_video_impl(proximo.url, proximo.titulo, proximo.canal);
                } else {
                    if let Some(video) = &self.d.video_embutido {
                        video.ocultar();
                    }
                    self.definir_barra_visivel_estado(false);
                    self.limpar_estado_legendas();
                    self.sair_modo_player();
                    self.atualizar_estado("Vídeo concluído.", false);
                    self.mostrar_toast("Vídeo concluído.");
                }
            }
            EventoPlayer::Falha(motivo) => {
                let inicio = self.d.posicao_atual.map(|(segundos, _)| segundos as f64);
                let pode_retry = self.d.tentativas_reproducao == 0
                    && inicio.unwrap_or(0.0) < 30.0
                    && ytdlp::falha_transitoria_inicio(&motivo);
                if pode_retry {
                    if let (Some(url), Some(video)) =
                        (self.d.url_atual.clone(), self.d.video_atual_resumo.clone())
                    {
                        eprintln!(
                            "Falha transitória na reprodução; tentando novamente (1/1): {motivo}"
                        );
                        self.iniciar_video_impl(
                            url,
                            video.titulo,
                            video.canal,
                            inicio,
                            self.d.tentativas_reproducao + 1,
                        );
                        return;
                    }
                }
                let dica = ytdlp::dica_para_texto(&motivo)
                    .unwrap_or("Veja ~/.cache/rusttube/mpv.log para detalhes.");
                self.atualizar_estado(&format!("Falha na reprodução: {motivo}. {dica}"), true);
                eprintln!("Falha na reprodução: {motivo}");
            }
        }
    }

    fn aplicar_estado(&mut self, estado: &player::EstadoPlayer) {
        self.d.video_ocioso = estado.ocioso;
        self.d.aspecto_video = estado.aspecto;
        self.ajustar_video_embutido();
        self.sincronizar_panscan();

        let carregando = self.barra_visivel
            && !estado.fim
            && estado.duracao.is_none()
            && estado.posicao.unwrap_or(0.0) <= 0.0;
        self.d.carregando_video = carregando;
        self.d.pausado = estado.pausado || estado.ocioso;
        if !carregando {
            let duracao = estado.duracao.unwrap_or(0.0);
            let posicao = estado.posicao.unwrap_or(0.0).max(0.0);
            if !self.d.ajustando_barra {
                self.d.posicao = posicao;
            }
            if duracao > 0.0 {
                self.d.duracao = Some(duracao);
            }
            let total = if duracao > 0.0 {
                formato::duracao(Some(duracao as u64))
            } else {
                "--:--".to_string()
            };
            self.d.tempo_texto = format!("{} / {total}", formato::duracao(Some(posicao as u64)));
            self.atualizar_capitulo_ativo(posicao);
        }
        if let Some(volume) = estado.volume {
            self.d.volume_atual = volume;
            if volume > 0.5 {
                self.d.volume_antes_mudo = volume;
            }
        }
        if self.modo_player && (!estado.ocioso || estado.fim) {
            self.definir_barra_visivel_estado(true);
        }
        self.registrar_posicao_do_estado(estado);
        self.emitir_player();
    }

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
        let mudou = self.d.posicao_atual != Some((segundos, duracao));
        self.d.posicao_atual = Some((segundos, duracao));
        let intervalo = Duration::from_secs(5);
        if mudou && (estado.pausado || self.d.ultima_gravacao_posicao.elapsed() >= intervalo) {
            self.salvar_posicao_atual();
        }
    }

    pub(super) fn salvar_posicao_atual(&mut self) {
        if let (Some(id), Some((segundos, duracao))) =
            (self.d.video_hist_id.as_deref(), self.d.posicao_atual)
        {
            let _ = biblioteca::salvar_posicao_video(id, segundos, duracao);
        }
        self.d.ultima_gravacao_posicao = Instant::now();
    }

    fn verificar_sponsorblock(&mut self, estado: &player::EstadoPlayer) {
        if !self.d.sponsorblock_ativo || self.d.segmentos.is_empty() {
            return;
        }
        let Some(posicao) = estado.posicao else {
            return;
        };
        if estado.pausado || estado.ocioso {
            return;
        }
        let Some((destino, segmento)) = sponsorblock::salto_para(posicao, &self.d.segmentos) else {
            return;
        };
        if self
            .d
            .ultimo_salto
            .is_some_and(|ultimo| (ultimo - destino).abs() < 1.0)
        {
            return;
        }
        self.d.ultimo_salto = Some(destino);
        let categoria = segmento.categoria.clone();
        self.atualizar_estado(
            &format!("SponsorBlock: pulando trecho ({categoria})…"),
            false,
        );
        self.executar_controle(move || player::ir_para(destino));
    }

    fn preparar_video_embutido(&mut self) -> Option<u64> {
        if self.d.video_embutido.is_some() {
            self.ajustar_video_embutido();
            return self.d.video_embutido.as_ref().map(|v| v.id());
        }
        let Some(parent) = embutido::xid_janela_principal() else {
            self.atualizar_estado("Embed indisponível; usando janela externa do mpv.", false);
            return None;
        };
        let (x, y, largura, altura) = self.geometria_video_px();
        match embutido::JanelaVideo::criar(parent, x, y, largura, altura) {
            Some(video) => {
                let wid = video.id();
                self.d.video_embutido = Some(video);
                Some(wid)
            }
            None => {
                self.atualizar_estado("Embed indisponível; usando janela externa do mpv.", false);
                None
            }
        }
    }

    fn geometria_video_px(&self) -> (i32, i32, u32, u32) {
        let Some(g) = &self.d.geometria_video else {
            return (0, 0, 640, 360);
        };
        let escala = g.escala;
        (
            (g.x * escala).round() as i32,
            (g.y * escala).round() as i32,
            ((g.largura * escala).round().max(1.0)) as u32,
            ((g.altura * escala).round().max(1.0)) as u32,
        )
    }

    pub(super) fn ajustar_video_embutido(&mut self) {
        let recolhido = self.video_recolhido;
        let Some(video) = &self.d.video_embutido else {
            return;
        };
        let dialogo_aberto = !self.dialogo_aberto.to_string().is_empty();
        // Os menus/popups do Qt são janelas próprias acima do vídeo; não é
        // preciso (nem se deve) ocultar o mpv, o que deixaria a área preta.
        if !self.modo_player || recolhido || self.d.video_ocioso || dialogo_aberto {
            video.definir_cursor_oculto(false);
            video.ocultar();
            return;
        }
        let (x, y, largura, altura) = self.geometria_video_px();
        if largura < 32 || altura < 32 {
            return;
        }
        video.ajustar(x, y, largura, altura);
        video.mostrar();
    }

    fn aspecto_area_video(&self) -> Option<f64> {
        let g = self.d.geometria_video.as_ref()?;
        if g.largura > 0.0 && g.altura > 0.0 {
            Some(g.largura / g.altura)
        } else {
            None
        }
    }

    /// Em tela cheia com o player embutido, preenche a área do vídeo quando a
    /// diferença de proporção é pequena (a faixa da barra de controles),
    /// evitando barras laterais sem cortar conteúdo de vídeos com outra
    /// proporção.
    fn panscan_desejado(&self) -> bool {
        if !self.modo_player || !self.tela_cheia || self.video_recolhido {
            return false;
        }
        if self.d.video_embutido.is_none() {
            return false;
        }
        player::deve_preencher(self.d.aspecto_video, self.aspecto_area_video())
    }

    fn sincronizar_panscan(&mut self) {
        if self.d.video_embutido.is_none() && self.d.panscan_pedido.is_none() {
            return;
        }
        let desejado = self.panscan_desejado();
        if self.d.panscan_pedido == Some(desejado) {
            return;
        }
        self.d.panscan_pedido = Some(desejado);
        if self.d.panscan_tx.is_none() {
            self.d.panscan_tx = Some(iniciar_worker_panscan());
        }
        if let Some(tx) = &self.d.panscan_tx {
            let _ = tx.send(desejado);
        }
    }

    pub(super) fn entrar_modo_player(&mut self) {
        self.definir_modo_player_estado(true);
        self.definir_recolhido_estado(false);
        self.emitir_player();
        self.emitir_lateral();
        self.sincronizar_panscan();
    }

    pub(super) fn voltar_ao_player_impl(&mut self) {
        if self.d.video_atual.is_none() {
            return;
        }
        self.d.modo_historico = false;
        self.definir_historico_visivel(false);
        self.d.modo_fila = false;
        self.d.modo_inscricoes = false;
        self.d.modo_secoes = false;
        self.definir_modo_player_estado(true);
        self.definir_recolhido_estado(false);
        self.definir_barra_visivel_estado(true);
        self.emitir_player();
        self.emitir_lateral();
        self.emitir_detalhes();
        self.emitir_comentarios();
        self.ajustar_video_embutido();
        self.sincronizar_panscan();
    }

    pub(super) fn sair_modo_player(&mut self) {
        self.definir_modo_player_estado(false);
        self.definir_recolhido_estado(false);
        if let Some(video) = &self.d.video_embutido {
            video.definir_cursor_oculto(false);
            video.ocultar();
        }
        if self.tela_cheia {
            self.tela_cheia = false;
            self.tela_cheia_changed();
        }
        self.d.carregando_video = false;
        self.d.video_ocioso = true;
        self.emitir_player();
        self.emitir_lateral();
        self.sincronizar_panscan();
    }

    fn preparar_painel_assistindo(&mut self, video: &VideoResumo) {
        self.d.painel_titulo = video.titulo.clone();
        self.atualizar_cabecalho_detalhe(video);
        let descricao = video
            .descricao
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .unwrap_or("Sem descrição disponível.")
            .to_string();
        self.d.descricao_completa = descricao;
        self.d.descricao_expandida = false;
        self.preencher_capitulos();
        self.limpar_comentarios_impl();
        self.d.comentarios_status = "Carregando comentários…".to_string();
        self.d.comentarios_status_visivel = true;
        self.d.comentarios_proxima_pagina = None;
        self.d.comentarios_mais_visivel = false;
        self.d.comentarios_mais_sensivel = true;
        self.emitir_detalhes();
        self.emitir_comentarios();
    }

    fn atualizar_cabecalho_detalhe(&mut self, video: &VideoResumo) {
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
        self.d.painel_meta = meta.join(" • ");

        let mut reacoes = Vec::new();
        if let Some(n) = video.curtidas {
            reacoes.push(format!("👍 {}", formato::curtidas(n)));
        }
        if let Some(n) = video.contagem_comentarios {
            reacoes.push(format!("💬 {}", formato::comentarios(n)));
        }
        self.d.painel_curtidas = reacoes.join("  •  ");
    }

    fn aplicar_detalhes_video_impl(&mut self, video: &VideoResumo) {
        self.atualizar_cabecalho_detalhe(video);
        let descricao = video
            .descricao
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .unwrap_or("Sem descrição disponível.")
            .to_string();
        self.d.descricao_completa = descricao;
        self.d.descricao_expandida = false;
        self.preencher_capitulos();
        self.emitir_detalhes();
    }

    fn preencher_capitulos(&mut self) {
        let capitulos = formato::capitulos_da_descricao(&self.d.descricao_completa);
        self.d.capitulos = capitulos.into_iter().take(40).collect();
        self.d.capitulo_ativo = None;
    }

    fn atualizar_capitulo_ativo(&mut self, posicao: f64) {
        if self.d.capitulos.is_empty() {
            return;
        }
        let mut indice: Option<usize> = None;
        for (i, (inicio, _)) in self.d.capitulos.iter().enumerate() {
            if posicao + 0.25 >= *inicio {
                indice = Some(i);
            } else {
                break;
            }
        }
        if indice != self.d.capitulo_ativo {
            self.d.capitulo_ativo = indice;
            self.emitir_detalhes();
        }
    }

    pub(super) fn iniciar_carregamento_legendas_impl(&mut self) {
        self.d.geracao_legendas = self.d.geracao_legendas.wrapping_add(1);
        let geracao = self.d.geracao_legendas;
        if !self.d.legendas_ativo {
            return;
        }
        let Some(url) = self.d.url_atual.clone() else {
            return;
        };
        let idioma = self.d.legenda_idioma.clone();
        let retorno = self.retorno(|b: &mut Backend, msg: MsgVideo| b.tratar_msg_video(msg));
        thread::spawn(move || {
            let resultado = ytdlp::preparar_legendas(&url, idioma.as_deref());
            retorno(MsgVideo::LegendasCarregadas { geracao, resultado });
        });
    }

    fn limpar_estado_legendas(&mut self) {
        self.d.url_atual = None;
        self.d.geracao_legendas = self.d.geracao_legendas.wrapping_add(1);
        self.d.geracao_lista_legendas = self.d.geracao_lista_legendas.wrapping_add(1);
    }

    fn parar_impl(&mut self) {
        self.salvar_posicao_atual();
        let retorno = self.retorno(
            |b: &mut Backend, resultado: Result<(), Erro>| match resultado {
                Ok(()) => {
                    b.d.video_hist_id = None;
                    b.d.video_atual_resumo = None;
                    b.d.posicao_atual = None;
                    b.d.ajustando_barra = false;
                    b.definir_barra_visivel_estado(false);
                    if let Some(video) = &b.d.video_embutido {
                        video.ocultar();
                    }
                    b.limpar_estado_legendas();
                    b.sair_modo_player();
                    b.atualizar_estado("Reprodução parada.", false);
                    b.mostrar_toast("Reprodução parada.");
                }
                Err(erro) => b.mostrar_erro("Falha ao parar", &erro),
            },
        );
        thread::spawn(move || retorno(player::parar()));
    }

    fn recomecar_video_impl(&mut self) {
        if let Some(id) = self.d.video_hist_id.clone() {
            let _ = biblioteca::limpar_posicao_video(&id);
        }
        self.d.posicao_atual = None;
        self.d.ultima_gravacao_posicao = Instant::now();
        self.d.ajustando_barra = false;
        self.executar_controle(|| player::ir_para(0.0));
        self.mostrar_toast("Começando do início.");
    }
}

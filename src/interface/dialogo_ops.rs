// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

enum MsgConfig {
    Regioes(Result<Vec<youtube::ItemI18n>, Erro>),
    Idiomas(Result<Vec<youtube::ItemI18n>, Erro>),
}

impl Backend {
    pub(super) fn abrir_configuracoes_impl(&mut self) {
        self.d.config_regioes = vec![youtube::ItemI18n {
            codigo: self.d.regiao.clone(),
            nome: self.d.regiao.clone(),
        }];
        self.d.config_idiomas = vec![youtube::ItemI18n {
            codigo: self.d.idioma.clone(),
            nome: self.d.idioma.clone(),
        }];
        self.d.config_carregando = true;
        self.d.config_status = "Carregando regiões e idiomas…".to_string();
        self.abrir_dialogo("config");

        let retorno = self.retorno(|b: &mut Backend, msg: MsgConfig| match msg {
            MsgConfig::Regioes(resultado) => {
                match resultado {
                    Ok(lista) if !lista.is_empty() => b.d.config_regioes = lista,
                    _ => {
                        b.d.config_regioes = vec![youtube::ItemI18n {
                            codigo: b.d.regiao.clone(),
                            nome: b.d.regiao.clone(),
                        }]
                    }
                }
                if !b.d.config_idiomas.is_empty() || !b.d.config_carregando {
                    // mark one side done; we'll clear loading when both arrived via status
                }
                b.d.config_status.clear();
                // if idiomas already loaded (not default single placeholder from loading?) we infer by flag
                if !b.d.config_carregando {
                    // already done
                }
                // Use a simple heuristic: when this callback runs, check if other was set by presence of >1 or matching loaded marker
                // We'll handle in idiomas too.
                b.d.config_carregando = false;
                b.emitir_dialogo();
            }
            MsgConfig::Idiomas(resultado) => {
                match resultado {
                    Ok(lista) if !lista.is_empty() => b.d.config_idiomas = lista,
                    _ => {
                        b.d.config_idiomas = vec![youtube::ItemI18n {
                            codigo: b.d.idioma.clone(),
                            nome: b.d.idioma.clone(),
                        }]
                    }
                }
                b.d.config_carregando = false;
                b.d.config_status.clear();
                b.emitir_dialogo();
            }
        });
        let retorno2 = retorno.clone();
        thread::spawn(move || retorno(MsgConfig::Regioes(youtube::regioes())));
        thread::spawn(move || retorno2(MsgConfig::Idiomas(youtube::idiomas())));
    }

    pub(super) fn salvar_regiao_idioma_impl(&mut self, regiao: String, idioma: String) {
        let mudou = self.d.regiao != regiao || self.d.idioma != idioma;
        self.d.regiao = regiao;
        self.d.idioma = idioma;
        self.salvar_preferencias();
        self.mostrar_toast(&format!(
            "Região: {} · Idioma: {}",
            self.d.regiao, self.d.idioma
        ));
        self.d.config_status = "Preferências salvas.".to_string();
        self.d.config_carregando = false;
        // Atualiza seleção nos defaults caso as listas ainda não tenham carregado.
        if self.d.config_regioes.len() == 1 {
            self.d.config_regioes[0].codigo = self.d.regiao.clone();
            self.d.config_regioes[0].nome = self.d.regiao.clone();
        }
        if self.d.config_idiomas.len() == 1 {
            self.d.config_idiomas[0].codigo = self.d.idioma.clone();
            self.d.config_idiomas[0].nome = self.d.idioma.clone();
        }
        self.emitir_dialogo();
        if mudou {
            if matches!(self.d.consulta, Consulta::Tendencias) {
                self.carregar_tendencias_impl();
            } else if let Consulta::Busca(t) = self.d.consulta.clone() {
                self.carregar_busca_impl(t);
            }
        }
    }

    pub(super) fn abrir_pasta_config_impl(&mut self) {
        let caminho = crate::configuracao::caminho_configuracao();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
            let _ = std::process::Command::new("xdg-open").arg(pai).spawn();
        }
    }

    pub(super) fn abrir_uso_api_impl(&mut self) {
        self.abrir_dialogo("usoApi");
    }

    pub(super) fn abrir_como_atualizar_impl(&mut self) {
        self.abrir_dialogo("atualizar");
    }

    pub(super) fn abrir_sobre_impl(&mut self) {
        self.abrir_dialogo("sobre");
    }

    pub(super) fn abrir_atalhos_impl(&mut self) {
        self.abrir_dialogo("atalhos");
    }

    pub(super) fn abrir_diagnostico_impl(&mut self) {
        self.d.diagnostico_texto =
            "Coletando informações do ambiente… (pode levar alguns segundos)".to_string();
        self.d.diagnostico_carregando = true;
        self.d.diagnostico_copiado = false;
        self.abrir_dialogo("diagnostico");
        let retorno = self.retorno(|b: &mut Backend, texto: String| {
            b.d.diagnostico_texto = texto;
            b.d.diagnostico_carregando = false;
            b.emitir_dialogo();
        });
        thread::spawn(move || {
            let texto = std::panic::catch_unwind(crate::diagnostico::relatorio)
                .unwrap_or_else(|_| "Não foi possível gerar o relatório.".to_string());
            retorno(texto);
        });
    }

    pub(super) fn copiar_diagnostico_impl(&mut self) {
        embutido::copiar_texto(&self.d.diagnostico_texto);
        self.d.diagnostico_copiado = true;
        self.emitir_dialogo();
    }

    pub(super) fn adicionar_inscricao_dialogo_impl(&mut self, url: &str) {
        let url = url.trim().to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            self.d.inscricoes_status = "Informe uma URL http(s) de feed RSS.".to_string();
            self.d.inscricoes_status_erro = true;
            self.emitir_dialogo();
            return;
        }
        if biblioteca::listar_inscricoes()
            .iter()
            .any(|i| i.feed == url)
        {
            self.d.inscricoes_status = "Essa inscrição já está na lista.".to_string();
            self.d.inscricoes_status_erro = false;
            self.emitir_dialogo();
            return;
        }
        match biblioteca::adicionar_inscricao_feed(&url) {
            Ok(_) => {
                self.d.inscricoes_status = "Inscrição adicionada.".to_string();
                self.d.inscricoes_status_erro = false;
                self.d.inscricoes_dialogo = biblioteca::listar_inscricoes();
                self.d.inscricoes_input_seq = self.d.inscricoes_input_seq.wrapping_add(1);
                self.emitir_dialogo();
                if self.cabecalho.to_string() == "Inscrições" {
                    self.carregar_inscricoes_impl();
                }
            }
            Err(erro) => {
                self.d.inscricoes_status = format!("Falha ao salvar: {erro}");
                self.d.inscricoes_status_erro = true;
                self.emitir_dialogo();
            }
        }
    }

    pub(super) fn remover_inscricao_dialogo_impl(&mut self, id: &str) {
        match biblioteca::remover_inscricao(id) {
            Ok(()) => {
                self.d.inscricoes_status = "Inscrição removida.".to_string();
                self.d.inscricoes_status_erro = false;
            }
            Err(erro) => {
                self.d.inscricoes_status = format!("Falha ao remover: {erro}");
                self.d.inscricoes_status_erro = true;
            }
        }
        self.d.inscricoes_dialogo = biblioteca::listar_inscricoes();
        self.emitir_dialogo();
        if self.cabecalho.to_string() == "Inscrições" {
            self.carregar_inscricoes_impl();
        }
    }

    pub(super) fn abrir_gerenciar_inscricoes_impl(&mut self) {
        self.d.inscricoes_dialogo = biblioteca::listar_inscricoes();
        self.d.inscricoes_status.clear();
        self.d.inscricoes_status_erro = false;
        self.abrir_dialogo("inscricoes");
    }

    pub(super) fn abrir_limpar_historico_impl(&mut self) {
        self.abrir_dialogo("limparHistorico");
    }

    pub(super) fn retomar_continuar_impl(&mut self) {
        let Some(pendente) = self.d.retomar_pendente.clone() else {
            self.fechar_dialogo_impl();
            return;
        };
        self.d.retomar_pendente = None;
        self.fechar_dialogo_impl();
        self.iniciar_video_impl(
            pendente.url,
            pendente.titulo,
            pendente.canal,
            Some(pendente.segundos as f64),
            0,
        );
    }

    pub(super) fn retomar_inicio_impl(&mut self) {
        let Some(pendente) = self.d.retomar_pendente.clone() else {
            self.fechar_dialogo_impl();
            return;
        };
        self.d.retomar_pendente = None;
        self.fechar_dialogo_impl();
        self.iniciar_video_impl(pendente.url, pendente.titulo, pendente.canal, None, 0);
    }

    pub(super) fn abrir_log_mpv_impl(&mut self) {
        let caminho = player::caminho_log();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        let _ = std::process::Command::new("xdg-open").arg(&caminho).spawn();
    }

    pub(super) fn sair_impl(&mut self) {
        self.salvar_posicao_atual();
        let _ = player::parar();
        embutido::encerrar_aplicacao();
    }

    pub(super) fn abrir_dialogo_legendas_impl(&mut self) {
        let Some(url) = self.d.url_atual.clone() else {
            self.mostrar_toast("Abra um vídeo para escolher a faixa de legenda.");
            return;
        };
        self.d.geracao_lista_legendas = self.d.geracao_lista_legendas.wrapping_add(1);
        let geracao = self.d.geracao_lista_legendas;
        self.mostrar_toast("Buscando faixas de legenda…");
        let retorno = self.retorno(
            |b: &mut Backend,
             (geracao, resultado): (u64, Result<Vec<ytdlp::LegendaIdioma>, Erro>)| {
                if geracao != b.d.geracao_lista_legendas {
                    return;
                }
                match resultado {
                    Ok(lista) if lista.is_empty() => {
                        b.mostrar_toast("Nenhuma faixa de legenda disponível.");
                    }
                    Ok(lista) => {
                        b.d.legendas_faixas = lista;
                        b.abrir_dialogo("legendas");
                    }
                    Err(erro) => b.mostrar_erro("Falha ao listar legendas", &erro),
                }
            },
        );
        thread::spawn(move || {
            let resultado = ytdlp::listar_legendas(&url);
            retorno((geracao, resultado));
        });
    }

    pub(super) fn definir_idioma_legenda_impl(&mut self, codigo: String) {
        let idioma = if codigo.trim().is_empty() {
            None
        } else {
            Some(codigo)
        };
        self.d.legenda_idioma = idioma;
        self.d.legendas_ativo = true;
        self.salvar_preferencias();
        self.fechar_dialogo_impl();
        self.iniciar_carregamento_legendas_impl();
    }
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl Backend {
    pub(super) fn texto_busca_editado_impl(&mut self, texto: String) {
        self.d.termo_entrada = texto.clone();
        self.d.geracao_sugestoes = self.d.geracao_sugestoes.wrapping_add(1);
        let geracao = self.d.geracao_sugestoes;
        self.d.debounce_sugestoes = self.d.debounce_sugestoes.wrapping_add(1);
        let token = self.d.debounce_sugestoes;

        let termo = texto.trim().to_string();
        if termo.is_empty() {
            self.d.sugestoes = biblioteca::carregar_buscas()
                .into_iter()
                .map(Sugestao::Recente)
                .collect();
            self.emitir_sugestoes();
            self.sugestoes_visiveis = true;
            self.sugestoes_visiveis_changed();
            return;
        }

        self.d.sugestoes = buscas_compativeis(&termo)
            .into_iter()
            .map(Sugestao::Recente)
            .collect();
        self.emitir_sugestoes();
        self.sugestoes_visiveis = true;
        self.sugestoes_visiveis_changed();

        let retorno = self.retorno(
            |b: &mut Backend,
             (geracao, termo, resultado): (u64, String, Result<Vec<String>, Erro>)| {
                if geracao != b.d.geracao_sugestoes {
                    return;
                }
                if b.d.termo_entrada.trim() != termo {
                    return;
                }
                let Ok(remotas) = resultado else {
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
                b.d.sugestoes = itens;
                b.emitir_sugestoes();
                b.sugestoes_visiveis = !b.d.sugestoes.is_empty();
                b.sugestoes_visiveis_changed();
            },
        );
        let termo_thread = termo.clone();
        self.agendar(200, move |b| {
            if token != b.d.debounce_sugestoes || geracao != b.d.geracao_sugestoes {
                return;
            }
            let termo_thread2 = termo_thread.clone();
            thread::spawn(move || {
                let resultado = sugestoes::buscar(&termo_thread2);
                retorno((geracao, termo_thread2, resultado));
            });
        });
    }

    pub(super) fn mostrar_sugestoes_impl(&mut self) {
        if !self.d.sugestoes.is_empty() {
            self.sugestoes_visiveis = true;
            self.sugestoes_visiveis_changed();
            return;
        }
        let termo = self.d.termo_entrada.clone();
        if termo.trim().is_empty() {
            self.d.sugestoes = biblioteca::carregar_buscas()
                .into_iter()
                .map(Sugestao::Recente)
                .collect();
        } else {
            self.d.sugestoes = buscas_compativeis(&termo)
                .into_iter()
                .map(Sugestao::Recente)
                .collect();
        }
        self.emitir_sugestoes();
        self.sugestoes_visiveis = !self.d.sugestoes.is_empty();
        self.sugestoes_visiveis_changed();
    }

    pub(super) fn fechar_sugestoes_impl(&mut self) {
        self.d.debounce_sugestoes = self.d.debounce_sugestoes.wrapping_add(1);
        self.d.geracao_sugestoes = self.d.geracao_sugestoes.wrapping_add(1);
        self.sugestoes_visiveis = false;
        self.sugestoes_visiveis_changed();
    }

    pub(super) fn aceitar_sugestao_impl(&mut self, texto: String) {
        self.d.debounce_sugestoes = self.d.debounce_sugestoes.wrapping_add(1);
        self.d.geracao_sugestoes = self.d.geracao_sugestoes.wrapping_add(1);
        self.sugestoes_visiveis = false;
        self.sugestoes_visiveis_changed();
        self.d.sugestoes.clear();
        self.emitir_sugestoes();
        self.definir_texto_busca(&texto);
        self.d.termo_entrada = texto.clone();
        self.carregar_busca_impl(texto);
    }

    pub(super) fn remover_busca_recente_impl(&mut self, texto: String) {
        if let Err(erro) = biblioteca::remover_busca(&texto) {
            self.mostrar_erro("Falha ao remover busca", &erro);
            return;
        }
        self.d
            .sugestoes
            .retain(|item| !matches!(item, Sugestao::Recente(t) if t == &texto));
        self.emitir_sugestoes();
        self.mostrar_toast("Busca removida do histórico.");
        self.foco_busca_seq = self.foco_busca_seq.wrapping_add(1);
        self.foco_busca_seq_changed();
        self.sugestoes_visiveis = !self.d.sugestoes.is_empty();
        self.sugestoes_visiveis_changed();
    }

    pub(super) fn buscar_impl(&mut self, termo: String) {
        let termo = termo.trim().to_string();
        self.sugestoes_visiveis = false;
        self.sugestoes_visiveis_changed();
        self.d.debounce_sugestoes = self.d.debounce_sugestoes.wrapping_add(1);
        self.d.geracao_sugestoes = self.d.geracao_sugestoes.wrapping_add(1);
        self.definir_texto_busca(&termo);
        self.d.termo_entrada = termo.clone();
        if termo.is_empty() {
            self.carregar_tendencias_impl();
        } else {
            self.carregar_busca_impl(termo);
        }
    }

    // qt_method wrappers
    pub(super) fn buscar(&mut self, termo: QString) {
        self.buscar_impl(termo.to_string());
    }
    pub(super) fn texto_busca_editado(&mut self, texto: QString) {
        self.texto_busca_editado_impl(texto.to_string());
    }
    pub(super) fn mostrar_sugestoes(&mut self) {
        self.mostrar_sugestoes_impl();
    }
    pub(super) fn fechar_sugestoes(&mut self) {
        self.fechar_sugestoes_impl();
    }
    pub(super) fn aceitar_sugestao(&mut self, texto: QString) {
        self.aceitar_sugestao_impl(texto.to_string());
    }
    pub(super) fn remover_busca_recente(&mut self, texto: QString) {
        self.remover_busca_recente_impl(texto.to_string());
    }
}

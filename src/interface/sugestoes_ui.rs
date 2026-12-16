// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

impl JanelaPrincipal {
    /// Mostra recentes e agenda o autocomplete remoto com debounce.
    ///
    /// O atraso roda no loop principal (`glib`), sem uma thread dormindo por
    /// tecla; a requisição só nasce quando o usuário para de digitar.
    pub(super) fn solicitar_sugestoes(&mut self, termo: String, sender: &ComponentSender<Self>) {
        self.geracao_sugestoes += 1;
        let geracao = self.geracao_sugestoes;

        self.cancelar_debounce();

        if termo.is_empty() {
            let recentes = biblioteca::carregar_buscas()
                .into_iter()
                .map(Sugestao::Recente)
                .collect();
            self.definir_sugestoes(recentes, sender);
            return;
        }

        // Mostra já os recentes que combinam com o prefixo; a resposta remota
        // substitui/completa quando chegar.
        let recentes = buscas_compativeis(&termo)
            .into_iter()
            .map(Sugestao::Recente)
            .collect();
        self.definir_sugestoes(recentes, sender);

        let sender_sugestoes = sender.clone();
        let termo_thread = termo.clone();
        let debounce = Rc::clone(&self.debounce_sugestoes);
        let fonte = gtk::glib::timeout_add_local_once(Duration::from_millis(200), move || {
            // A fonte já disparou: limpa a célula para que um cancelamento
            // posterior não tente remover um id que não existe mais.
            debounce.set(None);
            thread::spawn(move || {
                let resultado = sugestoes::buscar(&termo_thread);
                enviar(
                    &sender_sugestoes,
                    Mensagem::SugestoesRecebidas {
                        geracao,
                        termo: termo_thread,
                        sugestoes: resultado,
                    },
                );
            });
        });
        self.debounce_sugestoes.set(Some(fonte));
    }

    /// Cancela a requisição de autocomplete agendada, se houver.
    pub(super) fn cancelar_debounce(&self) {
        if let Some(fonte) = self.debounce_sugestoes.take() {
            fonte.remove();
        }
    }

    /// Fecha e esvazia o dropdown de sugestões.
    pub(super) fn limpar_sugestoes(&mut self) {
        self.cancelar_debounce();
        let pop = self.sugestoes_popover.clone();
        gtk::glib::idle_add_local_once(move || pop.popdown());
        while let Some(filho) = self.sugestoes_lista.first_child() {
            self.sugestoes_lista.remove(&filho);
        }
        self.sugestoes.clear();
        self.sugestoes_textos.borrow_mut().clear();
    }

    /// Redesenha o dropdown de sugestões e o abre se houver itens.
    pub(super) fn definir_sugestoes(
        &mut self,
        itens: Vec<Sugestao>,
        sender: &ComponentSender<Self>,
    ) {
        while let Some(filho) = self.sugestoes_lista.first_child() {
            self.sugestoes_lista.remove(&filho);
        }

        {
            let mut textos = self.sugestoes_textos.borrow_mut();
            textos.clear();
            textos.extend(itens.iter().map(|item| item.texto().to_string()));
        }
        self.sugestoes = itens;

        let termo = self.entrada_busca.text().trim().to_string();
        for (indice, item) in self.sugestoes.iter().enumerate() {
            let cabecalho = match item {
                Sugestao::Recente(_) if indice == 0 => Some("Buscas recentes"),
                Sugestao::Remota(_)
                    if indice == 0
                        || matches!(self.sugestoes[indice - 1], Sugestao::Recente(_)) =>
                {
                    Some("Sugestões")
                }
                _ => None,
            };
            let linha = montar_linha_sugestao(item, &termo, sender, cabecalho);
            self.sugestoes_lista.append(&linha);
        }

        if self.sugestoes.is_empty() {
            let pop = self.sugestoes_popover.clone();
            gtk::glib::idle_add_local_once(move || pop.popdown());
            return;
        }

        // Deixa a primeira linha pronta para o Enter.
        if let Some(primeira) = self.sugestoes_lista.row_at_index(0) {
            self.sugestoes_lista.select_row(Some(&primeira));
        }
        self.sugestoes_popover.popup();
    }
}

/// Buscas recentes que começam com o termo digitado (sem diferenciar caixa).
pub(super) fn buscas_compativeis(termo: &str) -> Vec<String> {
    let prefixo = termo.trim().to_lowercase();
    if prefixo.is_empty() {
        return biblioteca::carregar_buscas();
    }

    biblioteca::carregar_buscas()
        .into_iter()
        .filter(|busca| busca.to_lowercase().starts_with(&prefixo))
        .collect()
}

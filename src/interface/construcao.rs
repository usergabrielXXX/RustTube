// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

pub(super) fn montar(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
) -> (Widgets, BarraPlayer) {
    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let (topo, busca) = montar_topo(janela, sender);
    let barra = montar_barra(sender);
    let (corpo, widgets) = montar_corpo(sender, &barra.revelador, &topo, busca);

    raiz.append(&topo);
    raiz.append(&corpo);

    // ToastOverlay fica acima de tudo para avisos curtos do libadwaita.
    widgets.toasts.set_child(Some(&raiz));
    janela.set_child(Some(&widgets.toasts));

    let tecla = gtk::EventControllerKey::new();
    let janela_tecla = janela.clone();
    let sender_tecla = sender.clone();
    tecla.connect_key_pressed(move |_, chave, _, modificadores| {
        if chave == gtk::gdk::Key::Escape {
            // Esc só sai da tela cheia; fechar a janela é papel do gerenciador.
            if janela_tecla.is_fullscreen() {
                janela_tecla.unfullscreen();
            }
            return gtk::glib::Propagation::Stop;
        }

        if let Some(foco) = gtk::prelude::GtkWindowExt::focus(&janela_tecla) {
            if foco.downcast_ref::<gtk::Text>().is_some()
                || foco.downcast_ref::<gtk::Entry>().is_some()
                || foco.downcast_ref::<gtk::SearchEntry>().is_some()
            {
                return gtk::glib::Propagation::Proceed;
            }
        }

        // Ignora atalhos com Ctrl/Alt para não conflitar com o desktop.
        if modificadores.contains(gtk::gdk::ModifierType::CONTROL_MASK)
            || modificadores.contains(gtk::gdk::ModifierType::ALT_MASK)
        {
            return gtk::glib::Propagation::Proceed;
        }

        match chave {
            gtk::gdk::Key::space | gtk::gdk::Key::k | gtk::gdk::Key::K => {
                let _ = sender_tecla.input_sender().send(Mensagem::AlternarPausa);
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::j | gtk::gdk::Key::J | gtk::gdk::Key::Left => {
                let _ = sender_tecla.input_sender().send(Mensagem::Mover(-10.0));
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::l | gtk::gdk::Key::L | gtk::gdk::Key::Right => {
                let _ = sender_tecla.input_sender().send(Mensagem::Mover(10.0));
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::m | gtk::gdk::Key::M => {
                let _ = sender_tecla.input_sender().send(Mensagem::AlternarMudo);
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::F11 => {
                let _ = sender_tecla
                    .input_sender()
                    .send(Mensagem::AlternarTelaCheia);
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::Up => {
                let _ = sender_tecla
                    .input_sender()
                    .send(Mensagem::AjustarVolume(5.0));
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::Down => {
                let _ = sender_tecla
                    .input_sender()
                    .send(Mensagem::AjustarVolume(-5.0));
                gtk::glib::Propagation::Stop
            }
            _ => gtk::glib::Propagation::Proceed,
        }
    });
    janela.add_controller(tecla);

    (widgets, barra)
}

pub(super) fn montar_corpo(
    sender: &ComponentSender<JanelaPrincipal>,
    barra: &gtk::Revealer,
    topo: &gtk::CenterBox,
    busca: BuscaWidgets,
) -> (gtk::Box, Widgets) {
    let corpo = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    corpo.set_vexpand(true);

    let principal = gtk::Box::new(gtk::Orientation::Vertical, 0);
    principal.set_hexpand(true);

    let (revelador_video, area_video) = montar_area_video();

    let filtros = montar_filtros(sender);

    // Vídeo e barra ficam juntos, fixos no topo; a lista rola abaixo.
    principal.append(&revelador_video);
    principal.append(barra);
    principal.append(&filtros);

    let conteudo = gtk::Box::new(gtk::Orientation::Vertical, 0);
    conteudo.add_css_class("conteudo");
    conteudo.set_hexpand(true);
    conteudo.set_vexpand(true);
    conteudo.set_margin_start(32);
    conteudo.set_margin_end(50);
    conteudo.set_margin_top(20);
    conteudo.set_margin_bottom(24);

    let estado = gtk::Label::new(Some("Carregando…"));
    estado.add_css_class("estado");
    estado.set_xalign(0.0);
    estado.set_wrap(true);
    estado.set_margin_bottom(14);
    conteudo.append(&estado);

    // Grade simples (GtkGrid) para máxima estabilidade de layout/cliques.
    let grade = gtk::Grid::new();
    grade.set_column_spacing(16);
    grade.set_row_spacing(8);
    grade.set_column_homogeneous(true);
    grade.set_halign(gtk::Align::Fill);
    grade.set_hexpand(true);
    grade.set_valign(gtk::Align::Start);
    conteudo.append(&grade);

    let botao_mais = gtk::Button::with_label("Carregar mais");
    botao_mais.add_css_class("botao-mais");
    botao_mais.set_halign(gtk::Align::Center);
    botao_mais.set_margin_top(12);
    botao_mais.set_margin_bottom(8);
    botao_mais.set_visible(false);
    let sender_mais = sender.clone();
    botao_mais.connect_clicked(move |_| {
        let _ = sender_mais.input_sender().send(Mensagem::CarregarMais);
    });
    conteudo.append(&botao_mais);

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_hexpand(true);
    rolagem.set_vexpand(true);
    rolagem.set_child(Some(&conteudo));

    let sender_scroll = sender.clone();
    rolagem.vadjustment().connect_value_changed(move |adj| {
        let restante = adj.upper() - (adj.value() + adj.page_size());
        if restante < 400.0 {
            let _ = sender_scroll.input_sender().send(Mensagem::CarregarMais);
        }
    });

    let toasts = adw::ToastOverlay::new();

    // Coluna de recomendações do modo "assistindo" (oculta fora dele).
    let (coluna_direita, titulo_lateral, lista_lateral) = montar_coluna_direita(sender);
    coluna_direita.set_visible(false);

    principal.append(&rolagem);
    corpo.append(&principal);
    corpo.append(&coluna_direita);

    (
        corpo,
        Widgets {
            topo: topo.clone(),
            grade,
            rolagem,
            estado,
            filtros,
            area_video,
            revelador_video,
            botao_mais,
            coluna_direita,
            titulo_lateral,
            lista_lateral,
            entrada_busca: busca.entrada,
            sugestoes_popover: busca.popover,
            sugestoes_lista: busca.lista,
            sugestoes_textos: busca.textos,
            toasts,
        },
    )
}

pub(super) fn montar_filtros(sender: &ComponentSender<JanelaPrincipal>) -> gtk::Box {
    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    caixa.add_css_class("filtros");
    caixa.set_margin_start(16);
    caixa.set_margin_end(16);

    let rotulo = gtk::Label::new(Some("Filtros:"));
    rotulo.add_css_class("meta");
    caixa.append(&rotulo);

    let ordem = gtk::DropDown::from_strings(&["Relevância", "Data", "Visualizações", "Avaliação"]);
    ordem.set_selected(0);
    let s = sender.clone();
    ordem.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "date",
            2 => "viewCount",
            3 => "rating",
            _ => "relevance",
        };
        enviar(&s, Mensagem::DefinirFiltroOrdem(v.to_string()));
    });
    caixa.append(&ordem);

    let duracao = gtk::DropDown::from_strings(&[
        "Qualquer duração",
        "Curta (<4 min)",
        "Média (4-20)",
        "Longa (>20)",
    ]);
    duracao.set_selected(0);
    let s = sender.clone();
    duracao.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "short",
            2 => "medium",
            3 => "long",
            _ => "any",
        };
        enviar(&s, Mensagem::DefinirFiltroDuracao(v.to_string()));
    });
    caixa.append(&duracao);

    let ao_vivo = gtk::CheckButton::with_label("Ao vivo");
    let s = sender.clone();
    ao_vivo.connect_toggled(move |c| {
        enviar(&s, Mensagem::DefinirFiltroAoVivo(c.is_active()));
    });
    caixa.append(&ao_vivo);

    caixa
}

pub(super) fn montar_coluna_direita(
    sender: &ComponentSender<JanelaPrincipal>,
) -> (gtk::Box, gtk::Label, gtk::Box) {
    let coluna = gtk::Box::new(gtk::Orientation::Vertical, 0);
    coluna.add_css_class("coluna-lateral");
    coluna.set_width_request(360);
    coluna.set_hexpand(false);
    coluna.set_vexpand(true);

    let titulo = gtk::Label::new(Some("A seguir"));
    titulo.add_css_class("titulo-lateral");
    titulo.set_xalign(0.0);
    titulo.set_margin_start(16);
    titulo.set_margin_end(8);
    titulo.set_margin_top(14);
    titulo.set_margin_bottom(10);
    coluna.append(&titulo);

    let lista = gtk::Box::new(gtk::Orientation::Vertical, 4);
    lista.add_css_class("lista-lateral");
    lista.set_margin_start(8);
    lista.set_margin_end(8);
    lista.set_margin_bottom(12);

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_hexpand(true);
    rolagem.set_vexpand(true);
    rolagem.set_child(Some(&lista));
    coluna.append(&rolagem);

    let _ = sender;
    (coluna, titulo, lista)
}

pub(super) fn montar_area_video() -> (gtk::Revealer, gtk::DrawingArea) {
    let revelador = gtk::Revealer::new();
    revelador.set_transition_type(gtk::RevealerTransitionType::SlideDown);
    revelador.set_transition_duration(150);
    revelador.set_reveal_child(false);

    let area = gtk::DrawingArea::new();
    area.add_css_class("area-video");
    area.set_hexpand(true);
    area.set_size_request(-1, 360);
    area.set_vexpand(false);

    revelador.set_child(Some(&area));
    (revelador, area)
}

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;
use relm4::adw::prelude::MessageDialogExt;

pub(super) fn montar(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
) -> (Widgets, BarraPlayer) {
    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 0);

    let (topo, busca) = montar_topo(janela, sender);
    let barra = montar_barra(sender);
    let (corpo, widgets) = montar_corpo(janela, sender, &barra.revelador, &topo, busca);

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

pub(super) struct BarraLateralWidgets {
    pub barra: gtk::Box,
    pub rotulos: Vec<gtk::Label>,
    pub nav_inicio: gtk::Button,
    pub nav_inscricoes: gtk::Button,
    pub nav_fila: gtk::Button,
    pub nav_historico: gtk::Button,
}

fn montar_barra_lateral(sender: &ComponentSender<JanelaPrincipal>) -> BarraLateralWidgets {
    let barra = gtk::Box::new(gtk::Orientation::Vertical, 4);
    barra.add_css_class("barra-lateral");
    barra.set_margin_top(8);
    barra.set_margin_start(4);
    barra.set_margin_end(4);

    let toggle = gtk::Button::from_icon_name("open-menu-symbolic");
    toggle.add_css_class("flat");
    toggle.add_css_class("lateral-toggle");
    toggle.set_tooltip_text(Some("Recolher/expandir barra lateral"));
    toggle.set_halign(gtk::Align::Center);
    let s = sender.clone();
    toggle.connect_clicked(move |_| enviar(&s, Mensagem::AlternarBarraLateral));
    barra.append(&toggle);

    let mut rotulos = Vec::new();
    let botao = |icone: &str, rotulo: &str| {
        let botao = gtk::Button::new();
        botao.add_css_class("lateral");
        botao.set_cursor_from_name(Some("pointer"));
        botao.set_tooltip_text(Some(rotulo));
        let caixa = gtk::Box::new(gtk::Orientation::Vertical, 6);
        caixa.set_valign(gtk::Align::Center);
        let img = gtk::Image::from_icon_name(icone);
        img.set_pixel_size(20);
        let lbl = gtk::Label::new(Some(rotulo));
        caixa.append(&img);
        caixa.append(&lbl);
        botao.set_child(Some(&caixa));
        (botao, lbl)
    };

    let (inicio, lbl) = botao("go-home-symbolic", "Início");
    inicio.add_css_class("lateral-ativo");
    let s = sender.clone();
    inicio.connect_clicked(move |_| enviar(&s, Mensagem::CarregarTendencias));
    barra.append(&inicio);
    rotulos.push(lbl);

    let (inscricoes, lbl) = botao("folder-videos-symbolic", "Inscrições");
    let s = sender.clone();
    inscricoes.connect_clicked(move |_| enviar(&s, Mensagem::MostrarInscricoes));
    barra.append(&inscricoes);
    rotulos.push(lbl);

    let (fila, lbl) = botao("playlist-symbolic", "Fila");
    fila.set_tooltip_text(Some("Assistir depois (fila)"));
    let s = sender.clone();
    fila.connect_clicked(move |_| enviar(&s, Mensagem::MostrarFila));
    barra.append(&fila);
    rotulos.push(lbl);

    let (historico, lbl) = botao("document-open-recent-symbolic", "Histórico");
    let s = sender.clone();
    historico.connect_clicked(move |_| enviar(&s, Mensagem::MostrarHistorico));
    barra.append(&historico);
    rotulos.push(lbl);

    let (config, lbl) = botao("emblem-system-symbolic", "Config.");
    let s = sender.clone();
    config.connect_clicked(move |_| enviar(&s, Mensagem::AbrirConfiguracoes));
    barra.append(&config);
    rotulos.push(lbl);

    BarraLateralWidgets {
        barra,
        rotulos,
        nav_inicio: inicio,
        nav_inscricoes: inscricoes,
        nav_fila: fila,
        nav_historico: historico,
    }
}

pub(super) fn montar_corpo(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
    barra: &gtk::Revealer,
    topo: &gtk::CenterBox,
    busca: BuscaWidgets,
) -> (gtk::Box, Widgets) {
    let corpo = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    corpo.set_vexpand(true);

    let lateral = montar_barra_lateral(sender);
    let barra_lateral = lateral.barra.clone();
    let rotulos_laterais = lateral.rotulos.clone();
    corpo.append(&barra_lateral);

    let principal = gtk::Box::new(gtk::Orientation::Vertical, 0);
    principal.set_hexpand(true);

    let (revelador_video, area_video) = montar_area_video();

    let prefs = biblioteca::carregar_preferencias();
    let filtros_iniciais = FiltrosIniciais {
        ordem: prefs
            .ordem_busca
            .clone()
            .unwrap_or_else(|| "relevance".to_string()),
        duracao: prefs
            .duracao_busca
            .clone()
            .unwrap_or_else(|| "any".to_string()),
        ao_vivo: prefs.ao_vivo_busca.unwrap_or(false),
        definicao: prefs
            .definicao_busca
            .clone()
            .unwrap_or_else(|| "any".to_string()),
        legenda: prefs.legenda_busca.unwrap_or(false),
        incorporavel: prefs.incorporavel_busca.unwrap_or(false),
        periodo: prefs
            .periodo_busca
            .clone()
            .unwrap_or_else(|| "any".to_string()),
    };
    let (filtros, categorias_dropdown) = montar_filtros(sender, &filtros_iniciais);
    let cabecalho_canal = montar_cabecalho_canal(sender);

    // Barra exclusiva do histórico: busca local e limpeza com confirmação.
    let historico_barra = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    historico_barra.add_css_class("historico-barra");
    historico_barra.set_margin_start(16);
    historico_barra.set_margin_end(16);
    historico_barra.set_visible(false);

    let rotulo_historico = gtk::Label::new(Some("Buscar no histórico:"));
    rotulo_historico.add_css_class("meta");
    historico_barra.append(&rotulo_historico);

    let historico_busca = gtk::Entry::new();
    historico_busca.set_placeholder_text(Some("Título ou canal"));
    historico_busca.set_hexpand(true);
    let s = sender.clone();
    historico_busca.connect_changed(move |entrada| {
        enviar(&s, Mensagem::FiltrarHistorico(entrada.text().to_string()));
    });
    historico_barra.append(&historico_busca);

    let botao_limpar_historico = gtk::Button::with_label("Limpar histórico");
    botao_limpar_historico.add_css_class("botao-limpar-historico");
    let janela_limpar = janela.clone();
    let s = sender.clone();
    botao_limpar_historico.connect_clicked(move |_| {
        let dialogo = adw::MessageDialog::builder()
            .transient_for(&janela_limpar)
            .modal(true)
            .heading("Limpar histórico?")
            .body("Todos os vídeos e posições salvas serão removidos.")
            .build();
        dialogo.add_response("cancelar", "Cancelar");
        dialogo.add_response("limpar", "Limpar");
        dialogo.set_default_response(Some("cancelar"));
        dialogo.set_close_response("cancelar");
        let s = s.clone();
        dialogo.connect_response(None, move |_, resposta| {
            if resposta == "limpar" {
                enviar(&s, Mensagem::LimparHistorico);
            }
        });
        dialogo.present();
    });
    historico_barra.append(&botao_limpar_historico);

    // Vídeo e barra ficam juntos, fixos no topo; a lista rola abaixo.
    principal.append(&revelador_video);
    principal.append(barra);
    principal.append(&filtros);
    principal.append(&historico_barra);
    principal.append(&cabecalho_canal.caixa);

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

    // A grade é reposicionada pelo sinal de layout da janela (ver `init`).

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

    // `value_changed` dispara a cada pixel rolado. Sem filtro, isso enfileira
    // centenas de `CarregarMais` por segundo no main loop. Só reagimos uma vez
    // por aproximação ao fim, e somente quando o usuário está descendo.
    let ultimo_valor = Rc::new(Cell::new(0.0f64));
    let armado = Rc::new(Cell::new(true));
    let sender_scroll = sender.clone();
    rolagem.vadjustment().connect_value_changed(move |adj| {
        let valor = adj.value();
        let anterior = ultimo_valor.get();
        ultimo_valor.set(valor);

        let mut pode_disparar = armado.get();
        if valor < anterior - 20.0 {
            pode_disparar = true;
        }
        let restante = adj.upper() - (valor + adj.page_size());
        if restante > 350.0 {
            // Saiu da zona de paginação: rearma para a próxima descida.
            armado.set(true);
            return;
        }
        if !pode_disparar || valor <= anterior {
            armado.set(pode_disparar);
            return;
        }

        armado.set(false);
        enviar(&sender_scroll, Mensagem::CarregarMais);
    });

    let toasts = adw::ToastOverlay::new();

    // Painel de detalhes/comentários do modo "assistindo".
    let (
        painel_assistindo,
        detalhe_titulo,
        detalhe_meta,
        detalhe_curtidas,
        detalhe_descricao,
        comentarios_status,
        comentarios_box,
        botao_mais_comentarios,
        botao_toggle_descricao,
        capitulos_box,
    ) = montar_painel_assistindo(sender);

    // Coluna de recomendações do modo "assistindo" (oculta fora dele).
    let (coluna_direita, titulo_lateral, lista_lateral) = montar_coluna_direita(sender);
    coluna_direita.set_visible(false);

    principal.append(&painel_assistindo);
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
            historico_barra,
            historico_busca,
            categorias_dropdown,
            cabecalho_canal: cabecalho_canal.caixa,
            canal_avatar: cabecalho_canal.avatar,
            canal_avatar_imagem: cabecalho_canal.avatar_imagem,
            canal_titulo: cabecalho_canal.titulo,
            canal_detalhe: cabecalho_canal.detalhe,
            canal_descricao: cabecalho_canal.descricao,
            botao_inscrever_canal: cabecalho_canal.botao_inscrever,
            area_video,
            revelador_video,
            painel_assistindo,
            detalhe_titulo,
            detalhe_meta,
            detalhe_curtidas,
            detalhe_descricao,
            comentarios_status,
            comentarios_box,
            botao_mais_comentarios,
            botao_toggle_descricao,
            capitulos_box,
            botao_mais,
            coluna_direita,
            titulo_lateral,
            lista_lateral,
            barra_lateral,
            rotulos_laterais,
            nav_inicio: lateral.nav_inicio,
            nav_inscricoes: lateral.nav_inscricoes,
            nav_fila: lateral.nav_fila,
            nav_historico: lateral.nav_historico,
            entrada_busca: busca.entrada,
            sugestoes_popover: busca.popover,
            sugestoes_lista: busca.lista,
            sugestoes_textos: busca.textos,
            toasts,
        },
    )
}

pub(super) struct FiltrosIniciais {
    pub ordem: String,
    pub duracao: String,
    pub ao_vivo: bool,
    pub definicao: String,
    pub legenda: bool,
    pub incorporavel: bool,
    pub periodo: String,
}

pub(super) fn montar_filtros(
    sender: &ComponentSender<JanelaPrincipal>,
    iniciais: &FiltrosIniciais,
) -> (gtk::Box, gtk::DropDown) {
    // Um único botão na barra; todas as opções ficam dentro do popover.
    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    caixa.add_css_class("filtros");
    caixa.set_margin_start(16);
    caixa.set_margin_end(16);

    let botao = gtk::Button::new();
    botao.add_css_class("botao-filtros");
    botao.set_tooltip_text(Some("Filtros de tendências e busca"));
    let conteudo_botao = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let icone = gtk::Image::from_icon_name("funnel-symbolic");
    icone.set_pixel_size(16);
    conteudo_botao.append(&icone);
    conteudo_botao.append(&gtk::Label::new(Some("Filtros")));
    let distintivo = gtk::Label::new(None);
    distintivo.add_css_class("distintivo-filtros");
    distintivo.set_visible(false);
    conteudo_botao.append(&distintivo);
    botao.set_child(Some(&conteudo_botao));
    caixa.append(&botao);

    let popover = gtk::Popover::new();
    popover.add_css_class("popover-filtros");
    popover.set_parent(&botao);

    let painel = gtk::Grid::new();
    painel.add_css_class("filtros");
    painel.add_css_class("painel-filtros");
    painel.set_column_spacing(10);
    painel.set_row_spacing(10);
    painel.set_margin_top(6);
    painel.set_margin_bottom(6);
    painel.set_margin_start(6);
    painel.set_margin_end(6);

    let rotulo_geral = gtk::Label::new(Some("Filtros"));
    rotulo_geral.add_css_class("meta");
    rotulo_geral.set_xalign(0.0);
    painel.attach(&rotulo_geral, 0, 0, 5, 1);

    // Primeira linha: vale para tendências e busca.
    let categoria = gtk::DropDown::from_strings(&["Todas as categorias"]);
    categoria.set_selected(0);
    categoria.set_tooltip_text(Some("Categoria (tendências e busca)"));
    painel.attach(&categoria, 0, 1, 1, 1);

    let ordem = gtk::DropDown::from_strings(&["Relevância", "Data", "Visualizações", "Avaliação"]);
    ordem.set_selected(match iniciais.ordem.as_str() {
        "date" => 1,
        "viewCount" => 2,
        "rating" => 3,
        _ => 0,
    });
    painel.attach(&ordem, 1, 1, 1, 1);

    let duracao = gtk::DropDown::from_strings(&[
        "Qualquer duração",
        "Curta (<4 min)",
        "Média (4-20)",
        "Longa (>20)",
    ]);
    duracao.set_selected(match iniciais.duracao.as_str() {
        "short" => 1,
        "medium" => 2,
        "long" => 3,
        _ => 0,
    });
    painel.attach(&duracao, 2, 1, 1, 1);

    let ao_vivo = gtk::CheckButton::with_label("Ao vivo");
    ao_vivo.set_active(iniciais.ao_vivo);
    painel.attach(&ao_vivo, 3, 1, 1, 1);

    let rotulo_refinar = gtk::Label::new(Some("Refinar busca"));
    rotulo_refinar.add_css_class("meta");
    rotulo_refinar.set_xalign(0.0);
    painel.attach(&rotulo_refinar, 0, 2, 5, 1);

    // Segunda linha: refina apenas os resultados da busca.
    let tipo = gtk::DropDown::from_strings(&["Vídeos", "Canais", "Playlists"]);
    tipo.set_selected(0);
    tipo.set_tooltip_text(Some("Tipo de resultado da busca"));
    painel.attach(&tipo, 0, 3, 1, 1);

    let definicao = gtk::DropDown::from_strings(&["Qualquer definição", "HD", "Somente SD"]);
    definicao.set_selected(match iniciais.definicao.as_str() {
        "high" => 1,
        "standard" => 2,
        _ => 0,
    });
    definicao.set_tooltip_text(Some("Qualidade do vídeo"));
    painel.attach(&definicao, 1, 3, 1, 1);

    let legenda = gtk::CheckButton::with_label("Com legenda");
    legenda.set_tooltip_text(Some("Somente vídeos com legenda"));
    legenda.set_active(iniciais.legenda);
    painel.attach(&legenda, 2, 3, 1, 1);

    let incorporavel = gtk::CheckButton::with_label("Incorporável");
    incorporavel.set_tooltip_text(Some("Somente vídeos que podem ser incorporados"));
    incorporavel.set_active(iniciais.incorporavel);
    painel.attach(&incorporavel, 3, 3, 1, 1);

    let periodo = gtk::DropDown::from_strings(&[
        "Qualquer data",
        "Última hora",
        "Últimas 24 h",
        "Últimos 7 dias",
        "Últimos 30 dias",
    ]);
    periodo.set_selected(match iniciais.periodo.as_str() {
        "hour" => 1,
        "day" => 2,
        "week" => 3,
        "month" => 4,
        _ => 0,
    });
    periodo.set_tooltip_text(Some("Data de publicação"));
    painel.attach(&periodo, 4, 3, 1, 1);

    popover.set_child(Some(&painel));

    // O distintivo mostra quantos filtros estão fora do valor padrão.
    let atualizar_indicador = std::rc::Rc::new({
        let botao = botao.clone();
        let distintivo = distintivo.clone();
        let categoria = categoria.clone();
        let ordem = ordem.clone();
        let duracao = duracao.clone();
        let ao_vivo = ao_vivo.clone();
        let tipo = tipo.clone();
        let definicao = definicao.clone();
        let legenda = legenda.clone();
        let incorporavel = incorporavel.clone();
        let periodo = periodo.clone();
        move || {
            let ativos = [
                categoria.selected() != 0,
                ordem.selected() != 0,
                duracao.selected() != 0,
                ao_vivo.is_active(),
                tipo.selected() != 0,
                definicao.selected() != 0,
                legenda.is_active(),
                incorporavel.is_active(),
                periodo.selected() != 0,
            ]
            .into_iter()
            .filter(|ativo| *ativo)
            .count();
            if ativos == 0 {
                distintivo.set_text("");
                distintivo.set_visible(false);
                botao.remove_css_class("filtros-ativos");
                botao.set_tooltip_text(Some("Filtros de tendências e busca"));
            } else {
                distintivo.set_text(&ativos.to_string());
                distintivo.set_visible(true);
                botao.add_css_class("filtros-ativos");
                botao.set_tooltip_text(Some(&format!("{ativos} filtro(s) ativo(s)")));
            }
        }
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    categoria.connect_selected_notify(move |d| {
        enviar(&s, Mensagem::DefinirCategoriaIndice(d.selected()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    ordem.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "date",
            2 => "viewCount",
            3 => "rating",
            _ => "relevance",
        };
        enviar(&s, Mensagem::DefinirFiltroOrdem(v.to_string()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    duracao.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "short",
            2 => "medium",
            3 => "long",
            _ => "any",
        };
        enviar(&s, Mensagem::DefinirFiltroDuracao(v.to_string()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    ao_vivo.connect_toggled(move |c| {
        enviar(&s, Mensagem::DefinirFiltroAoVivo(c.is_active()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    tipo.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "channel",
            2 => "playlist",
            _ => "video",
        };
        enviar(&s, Mensagem::DefinirFiltroTipo(v.to_string()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    definicao.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "high",
            2 => "standard",
            _ => "any",
        };
        enviar(&s, Mensagem::DefinirFiltroDefinicao(v.to_string()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    legenda.connect_toggled(move |c| {
        enviar(&s, Mensagem::DefinirFiltroLegenda(c.is_active()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    incorporavel.connect_toggled(move |c| {
        enviar(&s, Mensagem::DefinirFiltroIncorporavel(c.is_active()));
        ind();
    });

    let ind = atualizar_indicador.clone();
    let s = sender.clone();
    periodo.connect_selected_notify(move |d| {
        let v = match d.selected() {
            1 => "hour",
            2 => "day",
            3 => "week",
            4 => "month",
            _ => "any",
        };
        enviar(&s, Mensagem::DefinirFiltroPeriodo(v.to_string()));
        ind();
    });

    // Abre/fecha o painel no clique; o adiamento evita o aviso de estado ativo.
    let menu_filtros = popover.clone();
    botao.connect_clicked(move |_| {
        let menu = menu_filtros.clone();
        gtk::glib::idle_add_local_once(move || {
            if menu.is_visible() {
                menu.popdown();
            } else {
                menu.popup();
            }
        });
    });

    atualizar_indicador();

    (caixa, categoria)
}

pub(super) fn montar_painel_assistindo(
    sender: &ComponentSender<JanelaPrincipal>,
) -> (
    gtk::ScrolledWindow,
    gtk::Label,
    gtk::Label,
    gtk::Label,
    gtk::Label,
    gtk::Label,
    gtk::Box,
    gtk::Button,
    gtk::Button,
    gtk::Box,
) {
    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caixa.add_css_class("painel-assistindo");
    caixa.set_margin_start(16);
    caixa.set_margin_end(16);
    caixa.set_margin_top(12);
    caixa.set_margin_bottom(16);

    let titulo = gtk::Label::new(Some("Selecione um vídeo"));
    titulo.add_css_class("watch-titulo");
    titulo.set_xalign(0.0);
    titulo.set_wrap(true);
    titulo.set_selectable(true);
    caixa.append(&titulo);

    let meta = gtk::Label::new(None);
    meta.add_css_class("watch-meta");
    meta.set_xalign(0.0);
    meta.set_wrap(true);
    meta.set_selectable(true);
    caixa.append(&meta);

    let curtidas = gtk::Label::new(None);
    curtidas.add_css_class("watch-curtidas");
    curtidas.set_xalign(0.0);
    curtidas.set_halign(gtk::Align::Start);
    curtidas.set_wrap(true);
    caixa.append(&curtidas);

    let descricao = gtk::Label::new(None);
    descricao.add_css_class("watch-descricao");
    descricao.set_xalign(0.0);
    descricao.set_wrap(true);
    descricao.set_selectable(true);
    caixa.append(&descricao);

    let botao_toggle_descricao = gtk::Button::with_label("Mostrar mais");
    botao_toggle_descricao.add_css_class("flat");
    botao_toggle_descricao.add_css_class("watch-toggle-descricao");
    botao_toggle_descricao.set_halign(gtk::Align::Start);
    botao_toggle_descricao.set_visible(false);
    let s = sender.clone();
    botao_toggle_descricao.connect_clicked(move |_| enviar(&s, Mensagem::AlternarDescricao));
    caixa.append(&botao_toggle_descricao);

    let capitulos_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    capitulos_box.add_css_class("capitulos-box");
    capitulos_box.set_visible(false);
    let capitulos_titulo = gtk::Label::new(Some("Capítulos"));
    capitulos_titulo.add_css_class("watch-comentarios-titulo");
    capitulos_titulo.set_xalign(0.0);
    capitulos_box.append(&capitulos_titulo);
    caixa.append(&capitulos_box);

    let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    sep.set_margin_top(8);
    sep.set_margin_bottom(4);
    caixa.append(&sep);

    let cabecalho_comentarios = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let titulo_comentarios = gtk::Label::new(Some("Comentários"));
    titulo_comentarios.add_css_class("watch-comentarios-titulo");
    titulo_comentarios.set_xalign(0.0);
    titulo_comentarios.set_hexpand(true);
    cabecalho_comentarios.append(&titulo_comentarios);

    let ordem_comentarios = gtk::DropDown::from_strings(&["Mais relevantes", "Mais recentes"]);
    ordem_comentarios.set_selected(0);
    ordem_comentarios.set_tooltip_text(Some("Ordem dos comentários"));
    let s = sender.clone();
    ordem_comentarios.connect_selected_notify(move |d| {
        let valor = match d.selected() {
            1 => "time",
            _ => "relevance",
        };
        enviar(&s, Mensagem::DefinirOrdemComentarios(valor.to_string()));
    });
    cabecalho_comentarios.append(&ordem_comentarios);
    caixa.append(&cabecalho_comentarios);

    let comentarios_status = gtk::Label::new(Some(""));
    comentarios_status.add_css_class("meta");
    comentarios_status.set_xalign(0.0);
    comentarios_status.set_wrap(true);
    caixa.append(&comentarios_status);

    let comentarios_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    comentarios_box.add_css_class("watch-comentarios");
    caixa.append(&comentarios_box);

    let botao_mais_comentarios = gtk::Button::with_label("Carregar mais comentários");
    botao_mais_comentarios.add_css_class("flat");
    botao_mais_comentarios.set_halign(gtk::Align::Start);
    botao_mais_comentarios.set_visible(false);
    let s = sender.clone();
    botao_mais_comentarios.connect_clicked(move |_| enviar(&s, Mensagem::CarregarMaisComentarios));
    caixa.append(&botao_mais_comentarios);

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_hexpand(true);
    rolagem.set_vexpand(true);
    rolagem.set_visible(false);
    rolagem.set_child(Some(&caixa));

    // Rolar os comentários recolhe o vídeo para cima; voltar ao topo o
    // reexibe, como o "assistir" do YouTube.
    let sender_rolagem = sender.clone();
    rolagem.vadjustment().connect_value_changed(move |adj| {
        let _ = sender_rolagem
            .input_sender()
            .send(Mensagem::RolagemComentarios(adj.value()));
    });

    (
        rolagem,
        titulo,
        meta,
        curtidas,
        descricao,
        comentarios_status,
        comentarios_box,
        botao_mais_comentarios,
        botao_toggle_descricao,
        capitulos_box,
    )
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

pub(super) struct CabecalhoCanalWidgets {
    pub caixa: gtk::Box,
    pub avatar: gtk::Label,
    pub avatar_imagem: gtk::Picture,
    pub titulo: gtk::Label,
    pub detalhe: gtk::Label,
    pub descricao: gtk::Label,
    pub botao_inscrever: gtk::Button,
}

pub(super) fn montar_cabecalho_canal(
    sender: &ComponentSender<JanelaPrincipal>,
) -> CabecalhoCanalWidgets {
    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caixa.add_css_class("cabecalho-canal");
    caixa.set_margin_start(16);
    caixa.set_margin_end(16);
    caixa.set_margin_top(8);
    caixa.set_margin_bottom(8);
    caixa.set_visible(false);

    let topo = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let avatar_caixa = gtk::Overlay::new();
    avatar_caixa.set_size_request(56, 56);
    avatar_caixa.set_halign(gtk::Align::Center);
    avatar_caixa.set_valign(gtk::Align::Start);
    let avatar = gtk::Label::new(Some("?"));
    avatar.add_css_class("avatar-canal");
    avatar.add_css_class("avatar-1");
    avatar.set_size_request(56, 56);
    avatar_caixa.set_child(Some(&avatar));
    let avatar_imagem = gtk::Picture::new();
    avatar_imagem.set_content_fit(gtk::ContentFit::Cover);
    avatar_imagem.set_can_shrink(true);
    avatar_imagem.set_size_request(56, 56);
    avatar_imagem.add_css_class("avatar-canal-imagem");
    avatar_imagem.set_visible(false);
    avatar_caixa.add_overlay(&avatar_imagem);
    topo.append(&avatar_caixa);

    let textos = gtk::Box::new(gtk::Orientation::Vertical, 4);
    textos.set_hexpand(true);
    let titulo = gtk::Label::new(Some("Canal"));
    titulo.add_css_class("canal-titulo");
    titulo.set_xalign(0.0);
    titulo.set_wrap(true);
    textos.append(&titulo);

    let detalhe = gtk::Label::new(None);
    detalhe.add_css_class("meta");
    detalhe.set_xalign(0.0);
    detalhe.set_wrap(true);
    textos.append(&detalhe);

    let descricao = gtk::Label::new(None);
    descricao.add_css_class("canal-descricao");
    descricao.set_xalign(0.0);
    descricao.set_wrap(true);
    descricao.set_lines(2);
    descricao.set_ellipsize(gtk::pango::EllipsizeMode::End);
    textos.append(&descricao);
    topo.append(&textos);
    caixa.append(&topo);

    let acoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let botao_uploads = gtk::Button::with_label("Vídeos");
    botao_uploads.add_css_class("flat");
    let s = sender.clone();
    botao_uploads.connect_clicked(move |_| {
        let _ = s.input_sender().send(Mensagem::MostrarUploadsCanal);
    });
    acoes.append(&botao_uploads);

    let botao_populares = gtk::Button::with_label("Populares");
    botao_populares.add_css_class("flat");
    let s = sender.clone();
    botao_populares.connect_clicked(move |_| {
        let _ = s.input_sender().send(Mensagem::MostrarPopularesCanal);
    });
    acoes.append(&botao_populares);

    let botao_playlists = gtk::Button::with_label("Playlists");
    botao_playlists.add_css_class("flat");
    let s = sender.clone();
    botao_playlists.connect_clicked(move |_| {
        let _ = s.input_sender().send(Mensagem::MostrarPlaylistsCanal);
    });
    acoes.append(&botao_playlists);

    let botao_secoes = gtk::Button::with_label("Seções");
    botao_secoes.add_css_class("flat");
    let s = sender.clone();
    botao_secoes.connect_clicked(move |_| {
        let _ = s.input_sender().send(Mensagem::MostrarSecoesCanal);
    });
    acoes.append(&botao_secoes);

    let botao_inscrever = gtk::Button::with_label("Inscrever (RSS)");
    botao_inscrever.add_css_class("flat");
    let s = sender.clone();
    botao_inscrever.connect_clicked(move |_| {
        let _ = s.input_sender().send(Mensagem::InscreverCanalAtual);
    });
    acoes.append(&botao_inscrever);
    caixa.append(&acoes);

    CabecalhoCanalWidgets {
        caixa,
        avatar,
        avatar_imagem,
        titulo,
        detalhe,
        descricao,
        botao_inscrever,
    }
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

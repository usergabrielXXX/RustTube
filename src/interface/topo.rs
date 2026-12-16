// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

/// Altura do campo de busca; usada também para deslocar o popover abaixo dela.
const ALTURA_CAIXA_BUSCA: i32 = 40;

pub(super) fn montar_topo(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
) -> (gtk::CenterBox, BuscaWidgets) {
    let topo = gtk::CenterBox::new();
    topo.add_css_class("topo");

    let marca = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    marca.set_valign(gtk::Align::Center);

    let bytes = gtk::glib::Bytes::from_static(include_bytes!("../../assets/rustacean-play.png"));
    let textura = gtk::gdk::Texture::from_bytes(&bytes).expect("ícone do RustTube");
    let play = gtk::Image::from_paintable(Some(&textura));
    play.add_css_class("logo-marca");
    play.set_pixel_size(36);
    play.set_valign(gtk::Align::Center);

    let nome = gtk::Label::new(Some("RustTube"));
    nome.add_css_class("logo-nome");

    let br = gtk::Label::new(Some("BR"));
    br.add_css_class("logo-br");
    br.set_valign(gtk::Align::Start);

    marca.append(&play);
    marca.append(&nome);
    marca.append(&br);
    topo.set_start_widget(Some(&marca));

    let entrada = gtk::Entry::new();
    entrada.add_css_class("busca");
    entrada.set_has_frame(false);
    entrada.set_placeholder_text(Some("Pesquisar"));
    entrada.set_hexpand(true);
    entrada.set_width_chars(1);
    entrada.set_max_width_chars(1);
    entrada.set_valign(gtk::Align::Center);

    let acao = botao_icone("system-search-symbolic", 20);
    acao.add_css_class("busca-acao");
    acao.set_tooltip_text(Some("Pesquisar"));

    let caixa_busca = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    caixa_busca.add_css_class("caixa-busca");
    caixa_busca.set_size_request(537, ALTURA_CAIXA_BUSCA);
    caixa_busca.set_hexpand(false);
    caixa_busca.set_overflow(gtk::Overflow::Hidden);
    caixa_busca.set_valign(gtk::Align::Center);
    caixa_busca.append(&entrada);
    caixa_busca.append(&acao);

    topo.set_center_widget(Some(&caixa_busca));

    // Dropdown de sugestões ancorado à caixa de busca. Não recebe foco para
    // que o usuário continue digitando enquanto ele está aberto.
    let sugestoes_popover = gtk::Popover::new();
    sugestoes_popover.set_parent(&caixa_busca);
    sugestoes_popover.set_position(gtk::PositionType::Bottom);
    // O GTK ancora o popover no centro vertical do pai; deslocar metade da
    // altura do campo o coloca logo abaixo da entrada, sem cobrir o texto.
    sugestoes_popover.set_has_arrow(false);
    sugestoes_popover.set_offset(0, ALTURA_CAIXA_BUSCA / 2);
    sugestoes_popover.add_css_class("sugestoes");
    sugestoes_popover.set_size_request(537, -1);
    sugestoes_popover.set_can_focus(false);
    sugestoes_popover.set_focus_on_click(false);
    sugestoes_popover.set_autohide(false);

    let sugestoes_lista = gtk::ListBox::new();
    sugestoes_lista.add_css_class("sugestoes-lista");
    sugestoes_lista.set_selection_mode(gtk::SelectionMode::Single);
    sugestoes_lista.set_activate_on_single_click(true);
    sugestoes_lista.set_can_focus(false);

    let rolagem_sugestoes = gtk::ScrolledWindow::new();
    rolagem_sugestoes.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem_sugestoes.set_max_content_height(400);
    rolagem_sugestoes.set_propagate_natural_height(true);
    rolagem_sugestoes.set_child(Some(&sugestoes_lista));

    let painel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    painel.add_css_class("sugestoes-painel");
    painel.append(&rolagem_sugestoes);

    let rodape = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    rodape.add_css_class("sugestoes-rodape");
    for (tecla, acao) in [("↑ ↓", "navegar"), ("Enter", "buscar"), ("Esc", "fechar")] {
        let caixa_dica = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        caixa_dica.set_valign(gtk::Align::Center);
        let chave = gtk::Label::new(Some(tecla));
        chave.add_css_class("sugestoes-tecla");
        let descricao = gtk::Label::new(Some(acao));
        descricao.add_css_class("sugestoes-dica");
        caixa_dica.append(&chave);
        caixa_dica.append(&descricao);
        rodape.append(&caixa_dica);
    }
    painel.append(&rodape);

    sugestoes_popover.set_child(Some(&painel));

    let sugestoes_textos: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    let sender_texto = sender.clone();
    entrada.connect_changed(move |campo| {
        let _ = sender_texto
            .input_sender()
            .send(Mensagem::TextoBusca(campo.text().to_string()));
    });

    // Ao focar, mostra o histórico (ou as sugestões do texto atual).
    let foco = gtk::EventControllerFocus::new();
    let sender_foco = sender.clone();
    foco.connect_enter(move |_| {
        let _ = sender_foco.input_sender().send(Mensagem::MostrarSugestoes);
    });
    let sender_sem_foco = sender.clone();
    foco.connect_leave(move |_| {
        let _ = sender_sem_foco
            .input_sender()
            .send(Mensagem::FecharSugestoes);
    });
    entrada.add_controller(foco);

    // Clicar no campo (mesmo já focado) reabre o dropdown.
    let clique_entrada = gtk::GestureClick::new();
    clique_entrada.set_propagation_phase(gtk::PropagationPhase::Capture);
    let sender_clique_entrada = sender.clone();
    clique_entrada.connect_released(move |_, _, _, _| {
        let _ = sender_clique_entrada
            .input_sender()
            .send(Mensagem::MostrarSugestoes);
    });
    entrada.add_controller(clique_entrada);

    let textos_ativos = sugestoes_textos.clone();
    let sender_ativos = sender.clone();
    sugestoes_lista.connect_row_activated(move |_, linha| {
        let indice = linha.index() as usize;
        if let Some(texto) = textos_ativos.borrow().get(indice).cloned() {
            let _ = sender_ativos
                .input_sender()
                .send(Mensagem::AceitarSugestao(texto));
        }
    });

    // Setas navegam, Enter aceita a linha selecionada e Esc fecha.
    let teclado = gtk::EventControllerKey::new();
    teclado.set_propagation_phase(gtk::PropagationPhase::Capture);
    let popover_teclado = sugestoes_popover.clone();
    let lista_teclado = sugestoes_lista.clone();
    let textos_teclado = sugestoes_textos.clone();
    let sender_teclado = sender.clone();
    teclado.connect_key_pressed(move |_, tecla, _, _| {
        if !popover_teclado.is_visible() {
            return gtk::glib::Propagation::Proceed;
        }

        match tecla {
            gtk::gdk::Key::Down | gtk::gdk::Key::Up => {
                let total = textos_teclado.borrow().len() as i32;
                if total == 0 {
                    return gtk::glib::Propagation::Proceed;
                }
                let atual = lista_teclado
                    .selected_row()
                    .map(|linha| linha.index())
                    .unwrap_or(-1);
                let proximo = if tecla == gtk::gdk::Key::Down {
                    if atual + 1 >= total {
                        0
                    } else {
                        atual + 1
                    }
                } else if atual <= 0 {
                    total - 1
                } else {
                    atual - 1
                };
                if let Some(linha) = lista_teclado.row_at_index(proximo) {
                    lista_teclado.select_row(Some(&linha));
                }
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::Escape => {
                popover_teclado.popdown();
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                let selecionada = lista_teclado
                    .selected_row()
                    .map(|linha| linha.index() as usize);
                let texto =
                    selecionada.and_then(|indice| textos_teclado.borrow().get(indice).cloned());
                match texto {
                    Some(texto) => {
                        let _ = sender_teclado
                            .input_sender()
                            .send(Mensagem::AceitarSugestao(texto));
                        gtk::glib::Propagation::Stop
                    }
                    None => gtk::glib::Propagation::Proceed,
                }
            }
            _ => gtk::glib::Propagation::Proceed,
        }
    });
    caixa_busca.add_controller(teclado);

    // Com autohide desligado (para não capturar o teclado), fechar ao clicar
    // fora da caixa de busca. Só age quando as sugestões estão visíveis, para
    // não interferir em outros cliques (ex.: menu do avatar).
    let clique_fora = gtk::GestureClick::new();
    clique_fora.set_propagation_phase(gtk::PropagationPhase::Capture);
    let caixa_clique = caixa_busca.clone();
    let janela_clique = janela.clone();
    let sender_clique = sender.clone();
    let popover_clique = sugestoes_popover.clone();
    clique_fora.connect_pressed(move |gesto, _, x, y| {
        // Observa o clique sem bloqueá-lo: o alvo (ex.: menu do avatar) deve
        // continuar funcionando mesmo quando o dropdown está aberto.
        gesto.set_state(gtk::EventSequenceState::Denied);

        if !popover_clique.is_visible() || caixa_clique.parent().is_none() {
            return;
        }

        let dentro = caixa_clique
            .compute_bounds(&janela_clique)
            .map(|limites| {
                let ponto = gtk::graphene::Point::new(x as f32, y as f32);
                limites.contains_point(&ponto)
            })
            .unwrap_or(false);
        if !dentro {
            enviar(&sender_clique, Mensagem::FecharSugestoes);
        }
    });
    janela.add_controller(clique_fora);

    // Botão comum + popover manual: o `MenuButton` desativava a si mesmo logo
    // após abrir o popover, fechando o menu no mesmo clique.
    let avatar = gtk::Button::new();
    avatar.add_css_class("avatar-botao");
    let letra = gtk::Label::new(Some("G"));
    letra.add_css_class("avatar");
    letra.set_size_request(32, 32);
    letra.set_halign(gtk::Align::Center);
    letra.set_valign(gtk::Align::Center);
    avatar.set_child(Some(&letra));
    avatar.set_tooltip_text(Some("Menu"));

    let menu = gtk::Popover::new();
    menu.set_position(gtk::PositionType::Bottom);
    menu.set_has_arrow(false);
    let menu_caixa = gtk::Box::new(gtk::Orientation::Vertical, 4);
    menu_caixa.set_margin_all(8);

    let atualizar = gtk::Button::with_label("Atualizar tendências");
    atualizar.add_css_class("flat");
    let sender_atualizar = sender.clone();
    atualizar.connect_clicked(move |_| enviar(&sender_atualizar, Mensagem::CarregarTendencias));

    let historico = gtk::Button::with_label("Histórico");
    historico.add_css_class("flat");
    let sender_h = sender.clone();
    historico.connect_clicked(move |_| enviar(&sender_h, Mensagem::MostrarHistorico));

    let inscricoes = gtk::Button::with_label("Inscrições");
    inscricoes.add_css_class("flat");
    let sender_i = sender.clone();
    inscricoes.connect_clicked(move |_| enviar(&sender_i, Mensagem::MostrarInscricoes));

    let fila = gtk::Button::with_label("Assistir depois");
    fila.add_css_class("flat");
    let sender_fila = sender.clone();
    fila.connect_clicked(move |_| enviar(&sender_fila, Mensagem::MostrarFila));

    let recentes = gtk::Button::with_label("Vídeos recentes das inscrições");
    recentes.add_css_class("flat");
    let sender_r = sender.clone();
    recentes.connect_clicked(move |_| enviar(&sender_r, Mensagem::MostrarVideosInscricoes));

    let voltar_lista = gtk::Button::with_label("Voltar à posição da lista");
    voltar_lista.add_css_class("flat");
    let sender_vl = sender.clone();
    voltar_lista.connect_clicked(move |_| enviar(&sender_vl, Mensagem::VoltarLista));

    let configuracoes = gtk::Button::with_label("Configurações…");
    configuracoes.add_css_class("flat");
    let sender_cfg = sender.clone();
    configuracoes.connect_clicked(move |_| enviar(&sender_cfg, Mensagem::AbrirConfiguracoes));

    let sair = gtk::Button::with_label("Sair");
    sair.add_css_class("flat");
    let janela_sair = janela.clone();
    sair.connect_clicked(move |_| janela_sair.close());

    menu_caixa.append(&atualizar);
    menu_caixa.append(&historico);
    menu_caixa.append(&inscricoes);
    menu_caixa.append(&fila);
    menu_caixa.append(&recentes);
    menu_caixa.append(&voltar_lista);
    menu_caixa.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    menu_caixa.append(&configuracoes);
    menu_caixa.append(&sair);

    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_max_content_height(480);
    scroll.set_propagate_natural_height(true);
    scroll.set_child(Some(&menu_caixa));
    menu.set_child(Some(&scroll));
    menu.set_parent(&avatar);

    // Fecha o menu ao escolher qualquer ação (os botões só existem aqui).
    // O popdown é adiado para fora do clique, evitando o aviso de estado ativo
    // quebrado do GTK quando o botão é desmontado/desativado durante o sinal.
    let mut filho = menu_caixa.first_child();
    while let Some(widget) = filho {
        let proximo = widget.next_sibling();
        if let Some(botao) = widget.downcast_ref::<gtk::Button>() {
            let menu_fechar = menu.clone();
            botao.connect_clicked(move |_| {
                let menu_fechar = menu_fechar.clone();
                gtk::glib::idle_add_local_once(move || menu_fechar.popdown());
            });
        }
        filho = proximo;
    }

    let menu_avatar = menu.clone();
    avatar.connect_clicked(move |_| {
        let menu_avatar = menu_avatar.clone();
        gtk::glib::idle_add_local_once(move || {
            if menu_avatar.is_visible() {
                menu_avatar.popdown();
            } else {
                menu_avatar.popup();
            }
        });
    });

    let fim = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    fim.set_valign(gtk::Align::Center);
    fim.append(&avatar);
    topo.set_end_widget(Some(&fim));

    let sender_acao = sender.clone();
    let entrada_acao = entrada.clone();
    acao.connect_clicked(move |_| {
        let _ = sender_acao
            .input_sender()
            .send(Mensagem::Buscar(entrada_acao.text().to_string()));
    });

    let sender_enter = sender.clone();
    entrada.connect_activate(move |campo| {
        let _ = sender_enter
            .input_sender()
            .send(Mensagem::Buscar(campo.text().to_string()));
    });

    (
        topo,
        BuscaWidgets {
            entrada,
            popover: sugestoes_popover,
            lista: sugestoes_lista,
            textos: sugestoes_textos,
        },
    )
}

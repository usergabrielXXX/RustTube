// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

pub(super) fn montar_barra(sender: &ComponentSender<JanelaPrincipal>) -> BarraPlayer {
    let revelador = gtk::Revealer::new();
    revelador.set_transition_type(gtk::RevealerTransitionType::SlideUp);
    revelador.set_transition_duration(200);

    let barra = gtk::Box::new(gtk::Orientation::Vertical, 0);
    barra.add_css_class("barra-player");

    // Linha fina de progresso na borda superior.
    let escala = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 1.0, 0.1);
    escala.add_css_class("progresso");
    escala.add_css_class("progresso-topo");
    escala.set_draw_value(false);
    escala.set_hexpand(true);
    escala.set_valign(gtk::Align::Center);
    escala.set_size_request(160, -1);

    let ajustando = Rc::new(Cell::new(false));
    let geracao_ajuste = Rc::new(Cell::new(0u64));

    let ajustando_busca = ajustando.clone();
    let geracao_busca = geracao_ajuste.clone();
    let sender_busca = sender.clone();
    escala.connect_change_value(move |_, _, valor| {
        // Enquanto arrasta, os eventos do mpv não mexem no controle. O seek
        // só é enviado quando o usuário para por um instante.
        ajustando_busca.set(true);
        let geracao = geracao_busca.get().wrapping_add(1);
        geracao_busca.set(geracao);

        let ajustando = ajustando_busca.clone();
        let geracao_ajuste = geracao_busca.clone();
        let sender = sender_busca.clone();
        let valor = valor.max(0.0);

        let _ = gtk::glib::timeout_add_local_once(Duration::from_millis(220), move || {
            if geracao_ajuste.get() == geracao {
                ajustando.set(false);
                let _ = sender.input_sender().send(Mensagem::IrPara(valor));
            }
        });

        gtk::glib::Propagation::Proceed
    });

    barra.append(&escala);

    let linha = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    linha.add_css_class("barra-linha");
    linha.set_valign(gtk::Align::Center);
    barra.append(&linha);

    let voltar = botao_icone("media-seek-backward-symbolic", 20);
    voltar.set_tooltip_text(Some("Voltar"));
    let sender_voltar = sender.clone();
    voltar.connect_clicked(move |_| enviar(&sender_voltar, Mensagem::PularAtras));
    linha.append(&voltar);

    let pausa = botao_icone("media-playback-pause-symbolic", 24);
    pausa.add_css_class("barra-pausa");
    pausa.set_tooltip_text(Some("Pausar/continuar (K/Espaço)"));
    let sender_pausa = sender.clone();
    pausa.connect_clicked(move |_| enviar(&sender_pausa, Mensagem::AlternarPausa));
    let icone_pausa = pausa
        .child()
        .and_downcast::<gtk::Image>()
        .expect("o botão de pausa contém uma imagem");
    linha.append(&pausa);

    let avancar = botao_icone("media-seek-forward-symbolic", 20);
    avancar.set_tooltip_text(Some("Avançar"));
    let sender_avancar = sender.clone();
    avancar.connect_clicked(move |_| enviar(&sender_avancar, Mensagem::PularFrente));
    linha.append(&avancar);

    // Volume em popover para manter a barra enxuta.
    let icone_volume = gtk::Image::from_icon_name("audio-volume-high-symbolic");
    icone_volume.set_pixel_size(20);
    let volume_botao = gtk::MenuButton::new();
    volume_botao.add_css_class("icone");
    volume_botao.set_cursor_from_name(Some("pointer"));
    volume_botao.set_tooltip_text(Some("Volume"));
    volume_botao.set_child(Some(&icone_volume));

    let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 130.0, 1.0);
    volume.add_css_class("volume");
    volume.set_draw_value(true);
    volume.set_value_pos(gtk::PositionType::Right);
    volume.set_digits(0);
    volume.set_size_request(170, -1);
    volume.set_valign(gtk::Align::Center);
    volume.set_value(100.0);
    volume.set_tooltip_text(Some("Volume (0–130%)"));

    let sender_volume = sender.clone();
    volume.connect_change_value(move |_, _, valor| {
        let _ = sender_volume.input_sender().send(Mensagem::Volume(valor));
        gtk::glib::Propagation::Proceed
    });

    let volume_popover = gtk::Popover::new();
    volume_popover.add_css_class("volume-popover");
    let volume_caixa = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    volume_caixa.set_margin_all(10);
    volume_caixa.append(&volume);
    volume_popover.set_child(Some(&volume_caixa));
    volume_botao.set_popover(Some(&volume_popover));
    linha.append(&volume_botao);

    let tempo = gtk::Label::new(Some("0:00 / --:--"));
    tempo.add_css_class("barra-tempo");
    tempo.set_valign(gtk::Align::Center);
    linha.append(&tempo);

    let espaco = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    espaco.set_hexpand(true);
    linha.append(&espaco);

    let autoplay = gtk::ToggleButton::new();
    autoplay.add_css_class("autoplay");
    autoplay.set_cursor_from_name(Some("pointer"));
    autoplay.set_tooltip_text(Some("Tocar o próximo da fila automaticamente"));
    let icone_autoplay = gtk::Image::from_icon_name("media-playback-start-symbolic");
    icone_autoplay.set_pixel_size(15);
    autoplay.set_child(Some(&icone_autoplay));
    let sender_autoplay = sender.clone();
    autoplay.connect_toggled(move |botao| {
        let _ = sender_autoplay
            .input_sender()
            .send(Mensagem::AlternarAutoplay(botao.is_active()));
    });
    linha.append(&autoplay);

    let engrenagem = gtk::Button::new();
    engrenagem.add_css_class("icone");
    engrenagem.set_cursor_from_name(Some("pointer"));
    engrenagem.set_tooltip_text(Some("Opções do player"));
    let icone_engrenagem = gtk::Image::from_icon_name("emblem-system-symbolic");
    icone_engrenagem.set_pixel_size(18);
    engrenagem.set_child(Some(&icone_engrenagem));

    let menu_player = gtk::Popover::new();
    menu_player.set_position(gtk::PositionType::Top);
    menu_player.set_has_arrow(false);
    menu_player.add_css_class("menu-player");
    let menu_player_caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);
    menu_player_caixa.set_margin_all(12);

    let titulo_menu = gtk::Label::new(Some("Configurações do player"));
    titulo_menu.add_css_class("titulo-menu-player");
    titulo_menu.set_xalign(0.0);
    menu_player_caixa.append(&titulo_menu);

    let rotulo_qualidade_menu = gtk::Label::new(Some("Qualidade"));
    rotulo_qualidade_menu.add_css_class("meta");
    rotulo_qualidade_menu.set_xalign(0.0);
    menu_player_caixa.append(&rotulo_qualidade_menu);

    // Botões em vez de `DropDown`: um popover dentro de outro popover deixa o
    // grab do GTK preso, travando os cliques da janela após a escolha.
    let qualidade_grade = gtk::Grid::new();
    qualidade_grade.set_column_homogeneous(true);
    qualidade_grade.set_column_spacing(4);
    qualidade_grade.set_row_spacing(4);
    let rotulos_qualidade = [
        "Auto", "720p", "480p", "360p", "1080p", "1440p", "2160p", "Melhor",
    ];
    let atual_qualidade = indice_qualidade(&player::qualidade_atual());
    let mut grupo_qualidade: Option<gtk::ToggleButton> = None;
    for (indice, rotulo) in rotulos_qualidade.iter().enumerate() {
        let botao = gtk::ToggleButton::with_label(rotulo);
        match &grupo_qualidade {
            Some(primeiro) => botao.set_group(Some(primeiro)),
            None => grupo_qualidade = Some(botao.clone()),
        }
        botao.set_active(indice as u32 == atual_qualidade);
        let sender_qualidade = sender.clone();
        let menu_fechar = menu_player.clone();
        let qualidade = qualidade_do_indice(indice as u32).to_string();
        botao.connect_clicked(move |_| {
            enviar(
                &sender_qualidade,
                Mensagem::DefinirQualidade(qualidade.clone()),
            );
            let menu_fechar = menu_fechar.clone();
            gtk::glib::idle_add_local_once(move || menu_fechar.popdown());
        });
        qualidade_grade.attach(&botao, (indice % 4) as i32, (indice / 4) as i32, 1, 1);
    }
    menu_player_caixa.append(&qualidade_grade);

    let rotulo_velocidade_menu = gtk::Label::new(Some("Velocidade"));
    rotulo_velocidade_menu.add_css_class("meta");
    rotulo_velocidade_menu.set_xalign(0.0);
    menu_player_caixa.append(&rotulo_velocidade_menu);

    let velocidade_grade = gtk::Grid::new();
    velocidade_grade.set_column_homogeneous(true);
    velocidade_grade.set_column_spacing(4);
    velocidade_grade.set_row_spacing(4);
    let rotulos_velocidade = ["0,5x", "0,75x", "1x", "1,25x", "1,5x", "2x"];
    let atual_velocidade = indice_velocidade(player::velocidade_atual());
    let mut grupo_velocidade: Option<gtk::ToggleButton> = None;
    for (indice, rotulo) in rotulos_velocidade.iter().enumerate() {
        let botao = gtk::ToggleButton::with_label(rotulo);
        match &grupo_velocidade {
            Some(primeiro) => botao.set_group(Some(primeiro)),
            None => grupo_velocidade = Some(botao.clone()),
        }
        botao.set_active(indice as u32 == atual_velocidade);
        let sender_velocidade = sender.clone();
        let menu_fechar = menu_player.clone();
        let velocidade = velocidade_do_indice(indice as u32);
        botao.connect_clicked(move |_| {
            enviar(&sender_velocidade, Mensagem::DefinirVelocidade(velocidade));
            let menu_fechar = menu_fechar.clone();
            gtk::glib::idle_add_local_once(move || menu_fechar.popdown());
        });
        velocidade_grade.attach(&botao, (indice % 4) as i32, (indice / 4) as i32, 1, 1);
    }
    menu_player_caixa.append(&velocidade_grade);

    let rotulo_pulo = gtk::Label::new(Some("Pulo dos botões/atalhos"));
    rotulo_pulo.add_css_class("meta");
    rotulo_pulo.set_xalign(0.0);
    menu_player_caixa.append(&rotulo_pulo);

    let pulo_grade = gtk::Grid::new();
    pulo_grade.set_column_homogeneous(true);
    pulo_grade.set_column_spacing(4);
    pulo_grade.set_row_spacing(4);
    let rotulos_pulo = ["5 s", "10 s", "15 s", "30 s"];
    let atual_pulo = crate::biblioteca::carregar_preferencias()
        .pulo_segundos
        .unwrap_or(5);
    let mut grupo_pulo: Option<gtk::ToggleButton> = None;
    for (indice, rotulo) in rotulos_pulo.iter().enumerate() {
        let valor: u32 = match indice {
            1 => 10,
            2 => 15,
            3 => 30,
            _ => 5,
        };
        let botao = gtk::ToggleButton::with_label(rotulo);
        match &grupo_pulo {
            Some(primeiro) => botao.set_group(Some(primeiro)),
            None => grupo_pulo = Some(botao.clone()),
        }
        botao.set_active(valor == atual_pulo);
        let sender_pulo = sender.clone();
        let menu_fechar = menu_player.clone();
        botao.connect_clicked(move |_| {
            enviar(&sender_pulo, Mensagem::DefinirPuloSegundos(valor));
            let menu_fechar = menu_fechar.clone();
            gtk::glib::idle_add_local_once(move || menu_fechar.popdown());
        });
        pulo_grade.attach(&botao, indice as i32, 0, 1, 1);
    }
    menu_player_caixa.append(&pulo_grade);

    let repetir = gtk::CheckButton::with_label("Repetir vídeo");
    repetir.set_active(player::repetir_atual());
    let sender_repetir = sender.clone();
    repetir.connect_toggled(move |botao| {
        let _ = sender_repetir
            .input_sender()
            .send(Mensagem::AlternarRepeticao(botao.is_active()));
    });
    menu_player_caixa.append(&repetir);

    let sponsor = gtk::CheckButton::with_label("Pular patrocinadores (SponsorBlock)");
    sponsor.set_active(
        biblioteca::carregar_preferencias()
            .sponsorblock
            .unwrap_or(true),
    );
    let sender_sponsor = sender.clone();
    sponsor.connect_toggled(move |_| {
        let _ = sender_sponsor
            .input_sender()
            .send(Mensagem::AlternarSponsorBlock);
    });
    menu_player_caixa.append(&sponsor);

    let rotulo_legendas_menu = gtk::Label::new(Some("Legendas"));
    rotulo_legendas_menu.add_css_class("meta");
    rotulo_legendas_menu.set_xalign(0.0);
    menu_player_caixa.append(&rotulo_legendas_menu);

    let check_legendas = gtk::CheckButton::with_label("Ativar legendas/CC");
    check_legendas.set_active(
        biblioteca::carregar_preferencias()
            .legendas
            .unwrap_or(false),
    );
    let sender_legendas = sender.clone();
    check_legendas.connect_toggled(move |botao| {
        let _ = sender_legendas
            .input_sender()
            .send(Mensagem::AlternarLegendas(botao.is_active()));
    });
    menu_player_caixa.append(&check_legendas);

    let escolher_legenda = gtk::Button::with_label("Idioma/faixa das legendas…");
    escolher_legenda.add_css_class("flat");
    let sender_escolher_legenda = sender.clone();
    let menu_fechar_legenda = menu_player.clone();
    escolher_legenda.connect_clicked(move |_| {
        let menu_fechar_legenda = menu_fechar_legenda.clone();
        let sender_escolher_legenda = sender_escolher_legenda.clone();
        gtk::glib::idle_add_local_once(move || {
            menu_fechar_legenda.popdown();
            let _ = sender_escolher_legenda
                .input_sender()
                .send(Mensagem::AbrirDialogoLegendas);
        });
    });
    menu_player_caixa.append(&escolher_legenda);

    let canal_atual = gtk::Button::with_label("Abrir canal do vídeo");
    canal_atual.add_css_class("flat");
    let sender_canal = sender.clone();
    canal_atual.connect_clicked(move |_| enviar(&sender_canal, Mensagem::AbrirCanalAtual));
    menu_player_caixa.append(&canal_atual);

    let assistir_depois = gtk::Button::with_label("Adicionar a Assistir depois");
    assistir_depois.add_css_class("flat");
    let sender_assistir_depois = sender.clone();
    let menu_fechar_assistir_depois = menu_player.clone();
    assistir_depois.connect_clicked(move |_| {
        enviar(&sender_assistir_depois, Mensagem::EnfileirarAtual);
        let menu_fechar = menu_fechar_assistir_depois.clone();
        gtk::glib::idle_add_local_once(move || menu_fechar.popdown());
    });
    menu_player_caixa.append(&assistir_depois);

    let fila_btn = gtk::Button::with_label("Tocar próximo da fila");
    fila_btn.add_css_class("flat");
    let sender_f = sender.clone();
    fila_btn.connect_clicked(move |_| enviar(&sender_f, Mensagem::TocarFila));
    menu_player_caixa.append(&fila_btn);

    let recomecar = gtk::Button::with_label("Começar do início");
    recomecar.add_css_class("flat");
    let sender_recomecar = sender.clone();
    let menu_fechar_recomecar = menu_player.clone();
    recomecar.connect_clicked(move |_| {
        enviar(&sender_recomecar, Mensagem::RecomecarVideo);
        let menu_fechar = menu_fechar_recomecar.clone();
        gtk::glib::idle_add_local_once(move || menu_fechar.popdown());
    });
    menu_player_caixa.append(&recomecar);

    let abrir_log = gtk::Button::with_label("Abrir log do mpv");
    abrir_log.add_css_class("flat");
    abrir_log.connect_clicked(move |_| {
        let caminho = crate::player::caminho_log();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
        }
        let _ = std::process::Command::new("xdg-open").arg(caminho).spawn();
    });
    menu_player_caixa.append(&abrir_log);

    let parar = gtk::Button::with_label("Parar reprodução");
    parar.add_css_class("flat");
    let sender_parar = sender.clone();
    parar.connect_clicked(move |_| enviar(&sender_parar, Mensagem::Parar));
    menu_player_caixa.append(&parar);

    let menu_scroll = gtk::ScrolledWindow::new();
    menu_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    menu_scroll.set_max_content_height(420);
    menu_scroll.set_propagate_natural_height(true);
    menu_scroll.set_child(Some(&menu_player_caixa));
    menu_player.set_child(Some(&menu_scroll));
    menu_player.set_parent(&engrenagem);

    let menu_engrenagem = menu_player.clone();
    engrenagem.connect_clicked(move |_| {
        let menu_engrenagem = menu_engrenagem.clone();
        gtk::glib::idle_add_local_once(move || {
            if menu_engrenagem.is_visible() {
                menu_engrenagem.popdown();
            } else {
                menu_engrenagem.popup();
            }
        });
    });
    linha.append(&engrenagem);

    let botao_video = botao_icone("view-conceal-symbolic", 18);
    botao_video.set_tooltip_text(Some("Ocultar vídeo para ver os comentários"));
    let sender_video = sender.clone();
    botao_video.connect_clicked(move |_| enviar(&sender_video, Mensagem::AlternarVideo));
    let icone_video = botao_video
        .child()
        .and_downcast::<gtk::Image>()
        .expect("o botão de vídeo contém uma imagem");
    linha.append(&botao_video);

    let tela_cheia = botao_icone("view-fullscreen-symbolic", 18);
    tela_cheia.set_tooltip_text(Some("Tela cheia do vídeo"));
    let sender_tela_cheia = sender.clone();
    tela_cheia.connect_clicked(move |_| enviar(&sender_tela_cheia, Mensagem::AlternarTelaCheia));
    let icone_tela_cheia = tela_cheia
        .child()
        .and_downcast::<gtk::Image>()
        .expect("o botão de tela cheia contém uma imagem");
    linha.append(&tela_cheia);

    revelador.set_child(Some(&barra));

    BarraPlayer {
        revelador,
        icone_pausa,
        escala,
        tempo,
        volume,
        icone_volume,
        autoplay,
        check_legendas,
        botao_video,
        icone_video,
        icone_tela_cheia,
        ajustando,
    }
}

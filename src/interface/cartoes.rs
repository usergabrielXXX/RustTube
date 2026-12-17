// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

fn etiqueta_retomar(posicao: Option<u64>) -> Option<gtk::Label> {
    let segundos = posicao?;
    let rotulo = gtk::Label::new(Some(&format!(
        "Continuar de {}",
        formato::duracao(Some(segundos))
    )));
    rotulo.add_css_class("retomar");
    rotulo.set_xalign(0.0);
    rotulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    Some(rotulo)
}

/// Botão que enfileira um vídeo em "Assistir depois".
pub(super) fn botao_assistir_depois(
    video: &VideoResumo,
    sender: &ComponentSender<JanelaPrincipal>,
) -> gtk::Button {
    let botao = botao_icone("list-add-symbolic", 16);
    botao.add_css_class("assistir-depois");
    botao.set_tooltip_text(Some("Adicionar a Assistir depois"));
    botao.set_focus_on_click(false);

    let sender_clique = sender.clone();
    let video_clique = video.clone();
    botao.connect_clicked(move |_| {
        let _ = sender_clique
            .input_sender()
            .send(Mensagem::AdicionarFila(Box::new(video_clique.clone())));
    });
    botao
}

/// Botão que remove um vídeo do histórico (só aparece nessa tela).
fn botao_remover_historico(id: &str, sender: &ComponentSender<JanelaPrincipal>) -> gtk::Button {
    let botao = botao_icone("user-trash-symbolic", 16);
    botao.add_css_class("remover-historico");
    botao.set_tooltip_text(Some("Remover do histórico"));
    botao.set_focus_on_click(false);

    let sender_clique = sender.clone();
    let id = id.to_string();
    botao.connect_clicked(move |_| {
        let _ = sender_clique
            .input_sender()
            .send(Mensagem::RemoverDoHistorico(id.clone()));
    });
    botao
}

pub(super) fn montar_cartao_lateral(
    video: &VideoResumo,
    indice: usize,
    sender: &ComponentSender<JanelaPrincipal>,
    posicao: Option<u64>,
) -> gtk::Box {
    let linha = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    linha.set_hexpand(true);

    let botao = gtk::Button::new();
    botao.add_css_class("cartao-lateral");
    botao.set_hexpand(true);
    botao.set_cursor_from_name(Some("pointer"));

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    caixa.set_margin_all(6);

    let miniatura = gtk::Overlay::new();
    miniatura.add_css_class("miniatura-lateral");
    miniatura.set_overflow(gtk::Overflow::Hidden);
    miniatura.set_size_request(168, 94);
    miniatura.set_halign(gtk::Align::Start);

    let caminho = youtube::caminho_miniatura(&video.id);
    if caminho.is_file() {
        let foto = gtk::Picture::new();
        foto.set_filename(Some(&caminho));
        foto.set_content_fit(gtk::ContentFit::Cover);
        foto.set_can_shrink(true);
        foto.set_halign(gtk::Align::Fill);
        foto.set_valign(gtk::Align::Fill);
        miniatura.set_child(Some(&foto));
    } else {
        let fundo = gtk::Label::new(Some("RustTube"));
        fundo.add_css_class("logo-nome");
        fundo.set_halign(gtk::Align::Center);
        fundo.set_valign(gtk::Align::Center);
        miniatura.set_child(Some(&fundo));
    }

    if video.ao_vivo {
        let etiqueta = etiqueta_miniatura("AO VIVO");
        etiqueta.add_css_class("ao-vivo");
        miniatura.add_overlay(&etiqueta);
    } else if let Some(segundos) = video.duracao_segundos {
        let etiqueta = etiqueta_miniatura(&formato::duracao(Some(segundos)));
        miniatura.add_overlay(&etiqueta);
    }

    if let Some(selos) = selos_miniatura(video) {
        miniatura.add_overlay(&selos);
    }

    let textos = gtk::Box::new(gtk::Orientation::Vertical, 0);
    textos.set_hexpand(true);
    textos.set_valign(gtk::Align::Start);

    let titulo = gtk::Label::new(Some(&video.titulo));
    titulo.add_css_class("titulo-video");
    titulo.set_wrap(true);
    titulo.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    titulo.set_lines(2);
    titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titulo.set_xalign(0.0);
    titulo.set_halign(gtk::Align::Fill);
    titulo.set_hexpand(true);

    let canal = video.canal.as_deref().unwrap_or("canal desconhecido");
    let canal_rotulo = gtk::Label::new(Some(canal));
    canal_rotulo.add_css_class("meta");
    canal_rotulo.set_xalign(0.0);
    canal_rotulo.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let partes = partes_meta(video);
    let meta = gtk::Label::new(Some(&partes.join(" • ")));
    meta.add_css_class("meta");
    meta.set_xalign(0.0);
    meta.set_ellipsize(gtk::pango::EllipsizeMode::End);

    textos.append(&titulo);
    textos.append(&canal_rotulo);
    textos.append(&meta);
    if let Some(retomar) = etiqueta_retomar(posicao) {
        textos.append(&retomar);
    }

    caixa.append(&miniatura);
    caixa.append(&textos);
    botao.set_child(Some(&caixa));

    let _ = indice;

    let sender_clique = sender.clone();
    let url = video.url.clone();
    let titulo_clique = video.titulo.clone();
    let canal_clique = video.canal.clone();
    botao.connect_clicked(move |_| {
        enviar(
            &sender_clique,
            Mensagem::AbrirVideo {
                url: url.clone(),
                titulo: titulo_clique.clone(),
                canal: canal_clique.clone(),
            },
        );
    });

    linha.append(&botao);

    let enfileirar = botao_assistir_depois(video, sender);
    enfileirar.set_valign(gtk::Align::Center);
    enfileirar.set_margin_end(4);
    linha.append(&enfileirar);

    linha
}

/// Monta uma linha da seção "Assistir depois" com número, cartão clicável e
/// botões para mover ou remover o item da fila.
pub(super) fn montar_linha_fila(
    video: &VideoResumo,
    indice: usize,
    total: usize,
    sender: &ComponentSender<JanelaPrincipal>,
    posicao: Option<u64>,
) -> gtk::Box {
    let linha = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    linha.add_css_class("linha-fila");
    linha.set_hexpand(true);

    let numero = gtk::Label::new(Some(&format!("{}.", indice + 1)));
    numero.add_css_class("fila-numero");
    numero.set_valign(gtk::Align::Center);
    numero.set_halign(gtk::Align::Center);
    numero.set_size_request(32, -1);
    linha.append(&numero);

    let botao = gtk::Button::new();
    botao.add_css_class("cartao-fila");
    botao.set_hexpand(true);
    botao.set_cursor_from_name(Some("pointer"));
    botao.set_tooltip_text(Some("Tocar agora (sai da fila ao iniciar)"));

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    caixa.set_margin_all(6);

    let miniatura = gtk::Overlay::new();
    miniatura.add_css_class("miniatura-fila");
    miniatura.set_overflow(gtk::Overflow::Hidden);
    miniatura.set_size_request(144, 81);
    miniatura.set_halign(gtk::Align::Start);
    miniatura.set_valign(gtk::Align::Center);

    let caminho = youtube::caminho_miniatura(&video.id);
    if caminho.is_file() {
        let foto = gtk::Picture::new();
        foto.set_filename(Some(&caminho));
        foto.set_content_fit(gtk::ContentFit::Cover);
        foto.set_can_shrink(true);
        foto.set_halign(gtk::Align::Fill);
        foto.set_valign(gtk::Align::Fill);
        miniatura.set_child(Some(&foto));
    } else {
        let fundo = gtk::Label::new(Some("RustTube"));
        fundo.add_css_class("logo-nome");
        fundo.set_halign(gtk::Align::Center);
        fundo.set_valign(gtk::Align::Center);
        miniatura.set_child(Some(&fundo));
    }

    if video.ao_vivo {
        let etiqueta = etiqueta_miniatura("AO VIVO");
        etiqueta.add_css_class("ao-vivo");
        miniatura.add_overlay(&etiqueta);
    } else if let Some(segundos) = video.duracao_segundos {
        let etiqueta = etiqueta_miniatura(&formato::duracao(Some(segundos)));
        miniatura.add_overlay(&etiqueta);
    }

    if let Some(selos) = selos_miniatura(video) {
        miniatura.add_overlay(&selos);
    }

    let textos = gtk::Box::new(gtk::Orientation::Vertical, 0);
    textos.set_hexpand(true);
    textos.set_valign(gtk::Align::Center);

    let titulo = gtk::Label::new(Some(&video.titulo));
    titulo.add_css_class("titulo-video");
    titulo.set_wrap(true);
    titulo.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    titulo.set_lines(2);
    titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titulo.set_xalign(0.0);
    titulo.set_halign(gtk::Align::Fill);
    titulo.set_hexpand(true);

    let canal = gtk::Label::new(Some(video.canal.as_deref().unwrap_or("canal desconhecido")));
    canal.add_css_class("meta");
    canal.set_xalign(0.0);
    canal.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let partes = partes_meta(video);
    let meta = gtk::Label::new(Some(&partes.join(" • ")));
    meta.add_css_class("meta");
    meta.set_xalign(0.0);
    meta.set_ellipsize(gtk::pango::EllipsizeMode::End);

    textos.append(&titulo);
    textos.append(&canal);
    textos.append(&meta);
    if let Some(retomar) = etiqueta_retomar(posicao) {
        textos.append(&retomar);
    }

    caixa.append(&miniatura);
    caixa.append(&textos);
    botao.set_child(Some(&caixa));

    let sender_clique = sender.clone();
    let url = video.url.clone();
    let titulo_clique = video.titulo.clone();
    let canal_clique = video.canal.clone();
    botao.connect_clicked(move |_| {
        enviar(
            &sender_clique,
            Mensagem::AbrirVideo {
                url: url.clone(),
                titulo: titulo_clique.clone(),
                canal: canal_clique.clone(),
            },
        );
    });
    linha.append(&botao);

    let subir = botao_icone("go-up-symbolic", 16);
    subir.add_css_class("flat");
    subir.set_valign(gtk::Align::Center);
    subir.set_tooltip_text(Some("Mover para cima"));
    subir.set_sensitive(indice > 0);
    let sender_subir = sender.clone();
    let id_subir = video.id.clone();
    subir.connect_clicked(move |_| {
        let _ = sender_subir.input_sender().send(Mensagem::MoverFila {
            id: id_subir.clone(),
            para_cima: true,
        });
    });
    linha.append(&subir);

    let descer = botao_icone("go-down-symbolic", 16);
    descer.add_css_class("flat");
    descer.set_valign(gtk::Align::Center);
    descer.set_tooltip_text(Some("Mover para baixo"));
    descer.set_sensitive(indice + 1 < total);
    let sender_descer = sender.clone();
    let id_descer = video.id.clone();
    descer.connect_clicked(move |_| {
        let _ = sender_descer.input_sender().send(Mensagem::MoverFila {
            id: id_descer.clone(),
            para_cima: false,
        });
    });
    linha.append(&descer);

    let remover = botao_icone("user-trash-symbolic", 16);
    remover.add_css_class("flat");
    remover.set_valign(gtk::Align::Center);
    remover.set_tooltip_text(Some("Remover da fila"));
    let sender_remover = sender.clone();
    let id_remover = video.id.clone();
    remover.connect_clicked(move |_| {
        let _ = sender_remover
            .input_sender()
            .send(Mensagem::RemoverFila(id_remover.clone()));
    });
    linha.append(&remover);

    linha
}

/// Monta uma linha da tela de inscrições: cartão clicável do canal com
/// avatar/inicial, nome e ID, além dos botões de vídeos RSS e remover.
pub(super) fn montar_cartao_inscricao(
    inscricao: &biblioteca::Inscricao,
    indice: usize,
    sender: &ComponentSender<JanelaPrincipal>,
) -> gtk::Box {
    let linha = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    linha.set_hexpand(true);

    let card = gtk::Button::new();
    card.add_css_class("flat");
    card.add_css_class("card-inscricao");
    card.set_halign(gtk::Align::Fill);
    card.set_hexpand(true);
    card.set_cursor_from_name(Some("pointer"));
    card.set_tooltip_text(Some(&inscricao.feed));

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    caixa.set_hexpand(true);
    caixa.set_margin_all(2);

    let caminho_avatar = youtube::caminho_miniatura(&format!("avatar-{}", inscricao.id));
    if caminho_avatar.is_file() {
        let foto = gtk::Picture::new();
        foto.set_filename(Some(&caminho_avatar));
        foto.set_content_fit(gtk::ContentFit::Cover);
        foto.set_can_shrink(true);
        foto.add_css_class("inscricao-avatar-imagem");
        foto.set_size_request(48, 48);
        foto.set_halign(gtk::Align::Center);
        foto.set_valign(gtk::Align::Center);
        caixa.append(&foto);
    } else {
        let avatar = gtk::Label::new(Some(&inicial(&inscricao.nome)));
        avatar.add_css_class("avatar-canal");
        avatar.add_css_class("inscricao-avatar");
        avatar.add_css_class(classe_avatar(indice));
        avatar.set_size_request(48, 48);
        avatar.set_halign(gtk::Align::Center);
        avatar.set_valign(gtk::Align::Center);
        caixa.append(&avatar);
    }

    let texto = gtk::Box::new(gtk::Orientation::Vertical, 2);
    texto.set_hexpand(true);
    texto.set_valign(gtk::Align::Center);
    let nome = gtk::Label::new(Some(&inscricao.nome));
    nome.add_css_class("card-title");
    nome.set_xalign(0.0);
    nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let detalhe = gtk::Label::new(Some(&format!("ID: {}", inscricao.id)));
    detalhe.add_css_class("card-meta");
    detalhe.set_xalign(0.0);
    detalhe.set_ellipsize(gtk::pango::EllipsizeMode::End);
    texto.append(&nome);
    texto.append(&detalhe);

    caixa.append(&texto);
    card.set_child(Some(&caixa));

    let sender_canal = sender.clone();
    let canal_id = inscricao.id.clone();
    card.connect_clicked(move |_| {
        enviar(&sender_canal, Mensagem::AbrirCanal(canal_id.clone()));
    });
    linha.append(&card);

    let botao_feed = gtk::Button::with_label("Vídeos (RSS)");
    botao_feed.add_css_class("flat");
    botao_feed.set_valign(gtk::Align::Center);
    let sender_feed = sender.clone();
    let nome_feed = inscricao.nome.clone();
    let feed = inscricao.feed.clone();
    let canal_id_feed = inscricao.id.clone();
    botao_feed.connect_clicked(move |_| {
        enviar(
            &sender_feed,
            Mensagem::MostrarFeedInscricao {
                nome: nome_feed.clone(),
                feed: feed.clone(),
                canal_id: canal_id_feed.clone(),
            },
        );
    });
    linha.append(&botao_feed);

    let remover = botao_icone("user-trash-symbolic", 16);
    remover.add_css_class("flat");
    remover.set_valign(gtk::Align::Center);
    remover.set_tooltip_text(Some("Remover inscrição"));
    let sender_remover = sender.clone();
    let chave = inscricao.id.clone();
    remover.connect_clicked(move |_| match biblioteca::remover_inscricao(&chave) {
        Ok(()) => {
            enviar(
                &sender_remover,
                Mensagem::Aviso("Inscrição removida.".to_string()),
            );
            enviar(&sender_remover, Mensagem::InscricoesAlteradas);
        }
        Err(erro) => {
            enviar(
                &sender_remover,
                Mensagem::Aviso(format!("Falha ao remover inscrição: {erro}")),
            );
        }
    });
    linha.append(&remover);

    linha
}

pub(super) fn montar_cartao(
    video: &VideoResumo,
    indice: usize,
    sender: &ComponentSender<JanelaPrincipal>,
    posicao: Option<u64>,
    removivel: bool,
) -> (gtk::Box, gtk::Grid) {
    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 0);
    cartao.add_css_class("cartao");
    cartao.set_hexpand(true);
    cartao.set_width_request(0);
    cartao.set_cursor_from_name(Some("pointer"));

    // `GtkOverlay` mede com tamanho constante, então o `AspectFrame` não
    // recebe altura-para-largura e a miniatura colapsa dentro da grade. Um
    // `GtkGrid` com o mesmo filho na única célula propaga a medida do
    // `GtkPicture` (altura-para-largura) e permite sobrepor a etiqueta.
    let miniatura = gtk::Grid::new();
    miniatura.add_css_class("miniatura");
    miniatura.set_overflow(gtk::Overflow::Hidden);
    miniatura.set_hexpand(true);

    let caminho = youtube::caminho_miniatura(&video.id);

    if caminho.is_file() {
        let foto = gtk::Picture::new();
        foto.set_filename(Some(&caminho));
        foto.set_content_fit(gtk::ContentFit::Cover);
        foto.set_can_shrink(true);
        foto.set_hexpand(true);
        foto.set_vexpand(true);
        foto.set_halign(gtk::Align::Fill);
        foto.set_valign(gtk::Align::Fill);
        miniatura.attach(&foto, 0, 0, 1, 1);
    } else {
        let fundo = gtk::Box::new(gtk::Orientation::Vertical, 0);
        fundo.add_css_class("miniatura-placeholder");
        fundo.set_hexpand(true);
        fundo.set_vexpand(true);
        fundo.set_halign(gtk::Align::Fill);
        fundo.set_valign(gtk::Align::Fill);
        let texto = gtk::Label::new(Some("RustTube"));
        texto.add_css_class("logo-nome");
        texto.set_halign(gtk::Align::Center);
        texto.set_valign(gtk::Align::Center);
        texto.set_vexpand(true);
        fundo.append(&texto);
        miniatura.attach(&fundo, 0, 0, 1, 1);
    }

    if video.ao_vivo {
        let etiqueta = etiqueta_miniatura("AO VIVO");
        etiqueta.add_css_class("ao-vivo");
        miniatura.attach(&etiqueta, 0, 0, 1, 1);
    } else if let Some(segundos) = video.duracao_segundos {
        let etiqueta = etiqueta_miniatura(&formato::duracao(Some(segundos)));
        miniatura.attach(&etiqueta, 0, 0, 1, 1);
    }

    if let Some(selos) = selos_miniatura(video) {
        miniatura.attach(&selos, 0, 0, 1, 1);
    }

    let assistir_depois = botao_assistir_depois(video, sender);
    assistir_depois.set_halign(gtk::Align::End);
    assistir_depois.set_valign(gtk::Align::Start);
    assistir_depois.set_margin_top(6);
    assistir_depois.set_margin_end(6);
    miniatura.attach(&assistir_depois, 0, 0, 1, 1);

    if removivel {
        let remover = botao_remover_historico(&video.id, sender);
        remover.set_halign(gtk::Align::Start);
        remover.set_valign(gtk::Align::Start);
        remover.set_margin_top(6);
        remover.set_margin_start(6);
        miniatura.attach(&remover, 0, 0, 1, 1);
    }

    // A moldura 16:9 mantém a miniatura proporcional em qualquer largura de
    // coluna (2 a 5 colunas na grade responsiva).
    let moldura = gtk::AspectFrame::new(0.5, 0.5, 16.0 / 9.0, false);
    moldura.add_css_class("miniatura-moldura");
    moldura.set_hexpand(true);
    moldura.set_overflow(gtk::Overflow::Hidden);
    moldura.set_child(Some(&miniatura));

    cartao.append(&moldura);

    let info = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    info.set_margin_top(12);
    info.set_hexpand(true);

    let canal = video.canal.as_deref().unwrap_or("canal desconhecido");

    let avatar = gtk::Label::new(Some(&inicial(canal)));
    avatar.add_css_class("avatar-canal");
    avatar.add_css_class(classe_avatar(indice));
    avatar.set_size_request(36, 36);
    avatar.set_halign(gtk::Align::Center);
    avatar.set_valign(gtk::Align::Start);

    let textos = gtk::Box::new(gtk::Orientation::Vertical, 0);
    textos.set_hexpand(true);
    textos.set_valign(gtk::Align::Start);

    let titulo = gtk::Label::new(Some(&video.titulo));
    titulo.add_css_class("titulo-video");
    titulo.set_wrap(true);
    titulo.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    titulo.set_lines(2);
    titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titulo.set_xalign(0.0);
    titulo.set_halign(gtk::Align::Fill);
    titulo.set_hexpand(true);

    let canal_rotulo = gtk::Button::with_label(canal);
    canal_rotulo.add_css_class("flat");
    canal_rotulo.add_css_class("canal");
    canal_rotulo.set_halign(gtk::Align::Start);
    if let Some(canal_id) = video.canal_id.clone() {
        let sender_canal = sender.clone();
        canal_rotulo.connect_clicked(move |_| {
            let _ = sender_canal
                .input_sender()
                .send(Mensagem::AbrirCanal(canal_id.clone()));
        });
    }

    let mut partes = vec![formato::visualizacoes_compactas(video.visualizacoes)];

    if let Some(publicado) = video
        .publicado_em
        .as_deref()
        .and_then(formato::tempo_relativo)
    {
        partes.push(publicado);
    }

    let meta = gtk::Label::new(Some(&partes.join(" • ")));
    meta.add_css_class("meta");
    meta.set_xalign(0.0);
    meta.set_ellipsize(gtk::pango::EllipsizeMode::End);

    textos.append(&titulo);
    textos.append(&canal_rotulo);
    textos.append(&meta);
    if let Some(retomar) = etiqueta_retomar(posicao) {
        textos.append(&retomar);
    }

    info.append(&avatar);
    info.append(&textos);

    cartao.append(&info);

    let clique = gtk::GestureClick::new();
    let sender_clique = sender.clone();
    let url = video.url.clone();
    let titulo_clique = video.titulo.clone();
    let canal_clique = video.canal.clone();
    clique.connect_released(move |_, _, _, _| {
        let _ = sender_clique.input_sender().send(Mensagem::AbrirVideo {
            url: url.clone(),
            titulo: titulo_clique.clone(),
            canal: canal_clique.clone(),
        });
    });
    cartao.add_controller(clique);

    (cartao, miniatura)
}

/// Coloca a foto na miniatura de um cartão já montado, sem recriar a grade.
///
/// Retorna `true` quando uma imagem foi anexada. Mantém as etiquetas de
/// duração/ao vivo por cima da foto e remove o espaço reservado "RustTube".
pub(super) fn preencher_miniatura(miniatura: &gtk::Grid, id: &str) -> bool {
    let mut filho = miniatura.first_child();
    while let Some(widget) = filho {
        if widget.downcast_ref::<gtk::Picture>().is_some() {
            return false;
        }
        filho = widget.next_sibling();
    }

    let caminho = youtube::caminho_miniatura(id);
    if !caminho.is_file() {
        return false;
    }

    // Remove o espaço reservado e separa etiquetas/selos para recolocá-los
    // por cima da foto.
    let mut sobreposicoes: Vec<gtk::Widget> = Vec::new();
    let mut filho = miniatura.first_child();
    while let Some(widget) = filho {
        let proximo = widget.next_sibling();
        if !widget.has_css_class("logo-nome") && !widget.has_css_class("miniatura-placeholder") {
            sobreposicoes.push(widget.clone());
        }
        miniatura.remove(&widget);
        filho = proximo;
    }

    let foto = gtk::Picture::new();
    foto.set_filename(Some(&caminho));
    foto.set_content_fit(gtk::ContentFit::Cover);
    foto.set_can_shrink(true);
    foto.set_hexpand(true);
    foto.set_vexpand(true);
    foto.set_halign(gtk::Align::Fill);
    foto.set_valign(gtk::Align::Fill);
    miniatura.attach(&foto, 0, 0, 1, 1);

    for sobreposicao in sobreposicoes {
        miniatura.attach(&sobreposicao, 0, 0, 1, 1);
    }

    true
}

/// Monta a linha de metadados do cartão: visualizações, data e extras
/// (espectadores ao vivo e contagem de comentários).
pub(super) fn partes_meta(video: &VideoResumo) -> Vec<String> {
    let mut partes = vec![formato::visualizacoes_compactas(video.visualizacoes)];
    if let Some(publicado) = video
        .publicado_em
        .as_deref()
        .and_then(formato::tempo_relativo)
    {
        partes.push(publicado);
    }
    if let Some(espectadores) = video.espectadores_ao_vivo {
        partes.push(format!(
            "{} assistindo",
            formato::numero_compacto(espectadores)
        ));
    }
    if let Some(comentarios) = video.contagem_comentarios {
        partes.push(format!(
            "{} comentários",
            formato::numero_compacto(comentarios)
        ));
    }
    partes
}

/// Selos exibidos no canto superior da miniatura (HD e legenda).
pub(super) fn selos_miniatura(video: &VideoResumo) -> Option<gtk::Box> {
    let mut textos: Vec<&str> = Vec::new();
    if video.hd {
        textos.push("HD");
    }
    if video.legendas {
        textos.push("CC");
    }
    if textos.is_empty() {
        return None;
    }

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    caixa.add_css_class("selos-miniatura");
    caixa.set_halign(gtk::Align::Start);
    caixa.set_valign(gtk::Align::Start);
    caixa.set_margin_start(8);
    caixa.set_margin_top(8);

    for texto in textos {
        let etiqueta = gtk::Label::new(Some(texto));
        etiqueta.add_css_class("etiqueta-extra");
        caixa.append(&etiqueta);
    }

    Some(caixa)
}

pub(super) fn etiqueta_miniatura(texto: &str) -> gtk::Label {
    let etiqueta = gtk::Label::new(Some(texto));
    etiqueta.add_css_class("duracao");
    etiqueta.set_halign(gtk::Align::End);
    etiqueta.set_valign(gtk::Align::End);
    etiqueta.set_margin_end(8);
    etiqueta.set_margin_bottom(8);
    etiqueta
}

pub(super) fn inicial(canal: &str) -> String {
    canal
        .trim()
        .chars()
        .next()
        .map(|caractere| caractere.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_string())
}

pub(super) fn classe_avatar(indice: usize) -> &'static str {
    const CLASSES: [&str; 6] = [
        "avatar-1", "avatar-2", "avatar-3", "avatar-4", "avatar-5", "avatar-6",
    ];

    CLASSES[indice % CLASSES.len()]
}

pub(super) fn botao_icone(icone: &str, tamanho: i32) -> gtk::Button {
    let botao = gtk::Button::new();
    botao.add_css_class("icone");
    botao.set_cursor_from_name(Some("pointer"));

    let imagem = gtk::Image::from_icon_name(icone);
    imagem.set_pixel_size(tamanho);
    botao.set_child(Some(&imagem));

    botao
}

/// Monta uma linha do dropdown de sugestões.
///
/// Buscas recentes ganham ícone de histórico e um botão para removê-las;
/// sugestões remotas ganham o ícone de pesquisa.
/// Destaca o termo digitado nas sugestões, escapando o restante do markup.
///
/// A comparação ignora maiúsculas/minúsculas. Se a conversão de caixa mudar o
/// tamanho em bytes do texto (caso raro em alguns alfabetos), o destaque é
/// omitido para não cortar caracteres no meio.
fn realcar_termo(texto: &str, termo: &str) -> String {
    let escapar = |valor: &str| gtk::glib::markup_escape_text(valor).to_string();
    let termo = termo.trim();
    if termo.is_empty() {
        return escapar(texto);
    }

    let minusculo = texto.to_lowercase();
    let termo_minusculo = termo.to_lowercase();
    if termo_minusculo.is_empty() || minusculo.len() != texto.len() {
        return escapar(texto);
    }

    let mut saida = String::new();
    let mut cursor = 0;
    while cursor < texto.len() {
        let Some(resto) = minusculo.get(cursor..) else {
            break;
        };
        let Some(encontrado) = resto.find(&termo_minusculo) else {
            break;
        };
        let inicio = cursor + encontrado;
        let fim = inicio + termo_minusculo.len();
        if !texto.is_char_boundary(inicio) || !texto.is_char_boundary(fim) {
            break;
        }
        if texto[inicio..fim].to_lowercase() != termo_minusculo {
            break;
        }
        saida.push_str(&escapar(&texto[cursor..inicio]));
        saida.push_str("<span weight=\"semibold\" foreground=\"#FF8A65\">");
        saida.push_str(&escapar(&texto[inicio..fim]));
        saida.push_str("</span>");
        cursor = fim;
    }
    saida.push_str(&escapar(&texto[cursor..]));
    saida
}

pub(super) fn montar_linha_sugestao(
    item: &Sugestao,
    termo: &str,
    sender: &ComponentSender<JanelaPrincipal>,
    cabecalho: Option<&str>,
) -> gtk::ListBoxRow {
    let (texto, icone) = match item {
        Sugestao::Recente(texto) => (texto, "document-open-recent-symbolic"),
        Sugestao::Remota(texto) => (texto, "system-search-symbolic"),
    };

    let linha = gtk::ListBoxRow::new();
    linha.set_activatable(true);
    linha.set_can_focus(false);
    linha.set_focus_on_click(false);

    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 4);
    caixa.add_css_class("sugestoes-linha");

    if let Some(titulo) = cabecalho {
        let titulo_cabecalho = gtk::Label::new(Some(titulo));
        titulo_cabecalho.add_css_class("sugestoes-cabecalho");
        titulo_cabecalho.set_xalign(0.0);
        caixa.append(&titulo_cabecalho);
    }

    let conteudo = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    conteudo.add_css_class("sugestoes-conteudo");

    let chip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    chip.add_css_class("sugestoes-icone");
    chip.set_halign(gtk::Align::Center);
    chip.set_valign(gtk::Align::Center);
    let imagem = gtk::Image::from_icon_name(icone);
    imagem.set_pixel_size(15);
    chip.append(&imagem);
    conteudo.append(&chip);

    let rotulo = gtk::Label::new(None);
    rotulo.add_css_class("sugestoes-texto");
    rotulo.set_xalign(0.0);
    rotulo.set_hexpand(true);
    rotulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    if termo.is_empty() {
        rotulo.set_text(texto);
    } else {
        rotulo.set_markup(&realcar_termo(texto, termo));
    }
    conteudo.append(&rotulo);

    if matches!(item, Sugestao::Recente(_)) {
        let remover = gtk::Button::new();
        remover.add_css_class("sugestoes-remover");
        remover.set_tooltip_text(Some("Remover do histórico de buscas"));
        remover.set_focus_on_click(false);

        let icone_remover = gtk::Image::from_icon_name("window-close-symbolic");
        icone_remover.set_pixel_size(13);
        remover.set_child(Some(&icone_remover));

        let termo = texto.clone();
        let sender_remover = sender.clone();
        remover.connect_clicked(move |_| {
            let _ = sender_remover
                .input_sender()
                .send(Mensagem::RemoverBuscaRecente(termo.clone()));
        });
        conteudo.append(&remover);
    }

    caixa.append(&conteudo);
    linha.set_child(Some(&caixa));
    linha
}

pub(super) fn extrair_parametro_url(texto: &str, nome: &str) -> Option<String> {
    let texto = texto.trim();
    let consulta = texto.split_once('?').map(|(_, q)| q).unwrap_or(texto);
    for par in consulta.split('&') {
        let mut partes = par.splitn(2, '=');
        let chave = partes.next().unwrap_or_default();
        let valor = partes.next().unwrap_or_default();
        if chave == nome && !valor.is_empty() {
            return Some(valor.to_string());
        }
    }
    // aceita colar só o ID da playlist
    if nome == "list"
        && (texto.starts_with("PL")
            || texto.starts_with("UU")
            || texto.starts_with("OL")
            || texto.starts_with("RD"))
        && !texto.contains(' ')
    {
        return Some(texto.to_string());
    }
    None
}

/// Monta um cartão simples para uma playlist do canal.
pub(super) fn montar_cartao_playlist(
    playlist: &youtube::PlaylistResumo,
    sender: &ComponentSender<JanelaPrincipal>,
) -> gtk::Box {
    let cartao = gtk::Box::new(gtk::Orientation::Vertical, 0);
    cartao.add_css_class("cartao");
    cartao.set_hexpand(true);
    cartao.set_width_request(0);
    cartao.set_cursor_from_name(Some("pointer"));

    let miniatura = gtk::Grid::new();
    miniatura.add_css_class("miniatura");
    miniatura.set_overflow(gtk::Overflow::Hidden);
    miniatura.set_hexpand(true);

    let fundo = gtk::Box::new(gtk::Orientation::Vertical, 0);
    fundo.add_css_class("logo-nome");
    fundo.set_halign(gtk::Align::Center);
    fundo.set_valign(gtk::Align::Center);
    let texto = gtk::Label::new(Some("Playlist"));
    texto.add_css_class("logo-nome");
    fundo.append(&texto);
    miniatura.attach(&fundo, 0, 0, 1, 1);

    if let Some(qtd) = playlist.quantidade_videos {
        let etiqueta = etiqueta_miniatura(&format!("{qtd} vídeos"));
        miniatura.attach(&etiqueta, 0, 0, 1, 1);
    }

    let moldura = gtk::AspectFrame::new(0.5, 0.5, 16.0 / 9.0, false);
    moldura.add_css_class("miniatura-moldura");
    moldura.set_hexpand(true);
    moldura.set_overflow(gtk::Overflow::Hidden);
    moldura.set_child(Some(&miniatura));
    cartao.append(&moldura);

    let info = gtk::Box::new(gtk::Orientation::Vertical, 2);
    info.set_margin_top(10);

    let titulo = gtk::Label::new(Some(&playlist.titulo));
    titulo.add_css_class("titulo-video");
    titulo.set_wrap(true);
    titulo.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    titulo.set_lines(2);
    titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titulo.set_xalign(0.0);
    info.append(&titulo);

    let canal = playlist.canal.as_deref().unwrap_or("Canal");
    let meta = gtk::Label::new(Some(canal));
    meta.add_css_class("meta");
    meta.set_xalign(0.0);
    meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
    info.append(&meta);

    cartao.append(&info);

    let clique = gtk::GestureClick::new();
    let sender_clique = sender.clone();
    let id = playlist.id.clone();
    clique.connect_released(move |_, _, _, _| {
        let _ = sender_clique
            .input_sender()
            .send(Mensagem::AbrirPlaylist(id.clone()));
    });
    cartao.add_controller(clique);

    cartao
}

#[cfg(test)]
mod testes {
    use super::realcar_termo;

    #[test]
    fn destaca_ocorrencia_ignorando_caixa() {
        let markup = realcar_termo("Rust e GTK", "gtk");
        assert!(markup.contains("<span weight=\"semibold\" foreground=\"#FF8A65\">GTK</span>"));
        assert!(markup.starts_with("Rust e "));
    }

    #[test]
    fn escapa_markup_do_texto() {
        let markup = realcar_termo("A & B <C>", "b");
        assert!(markup.starts_with("A &amp; "));
        assert!(markup.contains("<span weight=\"semibold\" foreground=\"#FF8A65\">B</span>"));
        assert!(markup.ends_with(" &lt;C&gt;"));
    }

    #[test]
    fn termo_vazio_apenas_escapa() {
        assert_eq!(realcar_termo("A & B", ""), "A &amp; B");
    }
}

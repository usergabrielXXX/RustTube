// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;

const ESTILO: &str = include_str!("../../gui/relm4/estilo.css");

pub(super) fn instalar_estilo() {
    let provedor = gtk::CssProvider::new();
    provedor.load_from_string(ESTILO);

    if let Some(tela) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &tela,
            &provedor,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Adiciona um atalho à janela nativa de atalhos do GTK.
pub(super) fn adicionar_atalho(grupo: &gtk::ShortcutsGroup, titulo: &str, acelerador: &str) {
    let atalho = gtk::ShortcutsShortcut::builder()
        .title(titulo)
        .accelerator(acelerador)
        .build();
    grupo.append(&atalho);
}

/// Mostra a janela nativa de atalhos do GTK4.
pub(super) fn mostrar_atalhos(janela: &gtk::ApplicationWindow) {
    let janela_atalhos = gtk::ShortcutsWindow::builder()
        .transient_for(janela)
        .modal(true)
        .title("Atalhos do RustTube")
        .build();

    let reproducao = gtk::ShortcutsSection::builder().title("Reprodução").build();
    reproducao.set_section_name(Some("reproducao"));
    let grupo = gtk::ShortcutsGroup::builder().title("Player").build();
    adicionar_atalho(&grupo, "Pausar ou continuar", "space");
    adicionar_atalho(&grupo, "Voltar 10 s", "j");
    adicionar_atalho(&grupo, "Avançar 10 s", "l");
    adicionar_atalho(&grupo, "Ativar ou desativar mudo", "m");
    adicionar_atalho(&grupo, "Aumentar volume", "Up");
    adicionar_atalho(&grupo, "Diminuir volume", "Down");
    adicionar_atalho(&grupo, "Tela cheia", "F11");
    adicionar_atalho(&grupo, "Sair da tela cheia", "Escape");
    reproducao.append(&grupo);
    janela_atalhos.add_section(&reproducao);

    let busca = gtk::ShortcutsSection::builder().title("Busca").build();
    busca.set_section_name(Some("busca"));
    let grupo = gtk::ShortcutsGroup::builder()
        .title("Campo de busca")
        .build();
    adicionar_atalho(&grupo, "Pesquisar", "Return");
    adicionar_atalho(&grupo, "Escolher sugestão", "Down");
    adicionar_atalho(&grupo, "Fechar sugestões", "Escape");
    busca.append(&grupo);
    janela_atalhos.add_section(&busca);

    janela_atalhos.present();
}

/// Mostra a janela de gerenciamento das inscrições RSS salvas.
///
/// A janela lê e grava direto em `biblioteca`, sem tocar no player ou na
/// consulta atual. Ao alterar a lista, avisa a janela principal para recarregar
/// a página de inscrições, se ela estiver aberta.
pub(super) fn mostrar_gerenciar_inscricoes(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
) {
    let dialogo = gtk::Window::builder()
        .transient_for(janela)
        .modal(true)
        .title("Gerenciar inscrições")
        .default_width(540)
        .default_height(420)
        .build();
    dialogo.add_css_class("janela");
    dialogo.set_destroy_with_parent(true);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

    let titulo = gtk::Label::new(Some("Inscrições RSS"));
    titulo.add_css_class("titulo-dialogo");
    titulo.set_xalign(0.0);
    raiz.append(&titulo);

    let dica = gtk::Label::new(Some(
        "Cole a URL do feed RSS de um canal, por exemplo:\n\
         https://www.youtube.com/feeds/videos.xml?channel_id=UC…",
    ));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    let entrada = gtk::Entry::new();
    entrada.set_placeholder_text(Some("https://…/feeds/videos.xml?channel_id=…"));
    entrada.set_hexpand(true);
    entrada.set_activates_default(true);

    let adicionar = gtk::Button::with_label("Adicionar");
    adicionar.add_css_class("suggested-action");

    let linha_nova = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    linha_nova.append(&entrada);
    linha_nova.append(&adicionar);
    raiz.append(&linha_nova);

    let status = gtk::Label::new(None);
    status.add_css_class("status-dialogo");
    status.set_xalign(0.0);
    status.set_wrap(true);
    raiz.append(&status);

    let lista = gtk::ListBox::new();
    lista.add_css_class("lista-inscricoes");
    lista.set_selection_mode(gtk::SelectionMode::None);

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_vexpand(true);
    rolagem.set_child(Some(&lista));
    raiz.append(&rolagem);

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    fechar.set_halign(gtk::Align::End);
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());
    raiz.append(&fechar);

    dialogo.set_default_widget(Some(&adicionar));
    dialogo.set_child(Some(&raiz));

    let lista_add = lista.clone();
    let status_add = status.clone();
    let entrada_add = entrada.clone();
    let sender_add = sender.clone();
    adicionar.connect_clicked(move |_| {
        let url = entrada_add.text().trim().to_string();
        if !url.starts_with("http://") && !url.starts_with("https://") {
            status_add.set_text("Informe uma URL http(s) de feed RSS.");
            status_add.add_css_class("erro");
            return;
        }
        if biblioteca::listar_inscricoes()
            .iter()
            .any(|i| i.feed == url)
        {
            status_add.set_text("Essa inscrição já está na lista.");
            status_add.remove_css_class("erro");
            return;
        }
        match biblioteca::adicionar_inscricao_feed(&url) {
            Ok(_) => {
                entrada_add.set_text("");
                status_add.set_text("Inscrição adicionada.");
                status_add.remove_css_class("erro");
                preencher_lista_inscricoes(&lista_add, &status_add, &sender_add);
                let _ = sender_add
                    .input_sender()
                    .send(Mensagem::InscricoesAlteradas);
            }
            Err(erro) => {
                status_add.set_text(&format!("Falha ao salvar: {erro}"));
                status_add.add_css_class("erro");
            }
        }
    });

    preencher_lista_inscricoes(&lista, &status, sender);
    dialogo.present();
}

/// Recria as linhas da lista de inscrições a partir do arquivo local.
fn preencher_lista_inscricoes(
    lista: &gtk::ListBox,
    status: &gtk::Label,
    sender: &ComponentSender<JanelaPrincipal>,
) {
    while let Some(filho) = lista.first_child() {
        lista.remove(&filho);
    }

    let inscricoes = biblioteca::listar_inscricoes();
    if inscricoes.is_empty() {
        let linha = gtk::ListBoxRow::new();
        linha.set_activatable(false);
        linha.set_selectable(false);
        let rotulo = gtk::Label::new(Some("Nenhuma inscrição salva."));
        rotulo.add_css_class("meta");
        rotulo.set_xalign(0.0);
        rotulo.set_margin_all(10);
        linha.set_child(Some(&rotulo));
        lista.append(&linha);
        return;
    }

    for ins in inscricoes {
        let linha = gtk::ListBoxRow::new();
        linha.set_activatable(false);
        linha.set_selectable(false);

        let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        caixa.set_margin_all(6);

        let texto = gtk::Box::new(gtk::Orientation::Vertical, 2);
        texto.set_hexpand(true);
        let nome = gtk::Label::new(Some(&ins.nome));
        nome.set_xalign(0.0);
        nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let detalhe = gtk::Label::new(Some(&ins.feed));
        detalhe.add_css_class("meta");
        detalhe.set_xalign(0.0);
        detalhe.set_ellipsize(gtk::pango::EllipsizeMode::End);
        detalhe.set_tooltip_text(Some(&ins.feed));
        texto.append(&nome);
        texto.append(&detalhe);

        let remover = gtk::Button::from_icon_name("user-trash-symbolic");
        remover.add_css_class("flat");
        remover.set_tooltip_text(Some("Remover inscrição"));

        let lista_remover = lista.clone();
        let status_remover = status.clone();
        let sender_remover = sender.clone();
        let chave = ins.id.clone();
        remover.connect_clicked(move |_| {
            match biblioteca::remover_inscricao(&chave) {
                Ok(()) => {
                    status_remover.set_text("Inscrição removida.");
                    status_remover.remove_css_class("erro");
                }
                Err(erro) => {
                    status_remover.set_text(&format!("Falha ao remover: {erro}"));
                    status_remover.add_css_class("erro");
                }
            }
            preencher_lista_inscricoes(&lista_remover, &status_remover, &sender_remover);
            let _ = sender_remover
                .input_sender()
                .send(Mensagem::InscricoesAlteradas);
        });

        caixa.append(&texto);
        caixa.append(&remover);
        linha.set_child(Some(&caixa));
        lista.append(&linha);
    }
}

/// Mostra a janela de configurações (região/idioma e atalhos úteis).
pub(super) fn mostrar_configuracoes(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
    regiao_atual: &str,
    idioma_atual: &str,
) {
    let dialogo = gtk::Window::builder()
        .transient_for(janela)
        .modal(true)
        .title("Configurações")
        .default_width(580)
        .default_height(640)
        .build();
    dialogo.add_css_class("janela");
    dialogo.set_destroy_with_parent(true);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 8);
    raiz.set_margin_all(14);

    let titulo = gtk::Label::new(Some("Configurações"));
    titulo.add_css_class("titulo-dialogo");
    titulo.set_xalign(0.0);
    raiz.append(&titulo);

    // --- Conteúdo ---
    let sec_conteudo = gtk::Label::new(Some("Conteúdo"));
    sec_conteudo.add_css_class("heading");
    sec_conteudo.set_xalign(0.0);
    raiz.append(&sec_conteudo);

    let dica = gtk::Label::new(Some(
        "A região afeta tendências e a busca. O idioma afeta nomes de categorias e resultados.",
    ));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    let linha_regiao = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let rotulo_regiao = gtk::Label::new(Some("Região:"));
    rotulo_regiao.set_xalign(0.0);
    rotulo_regiao.set_width_chars(10);
    linha_regiao.append(&rotulo_regiao);
    let dropdown_regiao = gtk::DropDown::from_strings(&["Carregando…"]);
    dropdown_regiao.set_hexpand(true);
    linha_regiao.append(&dropdown_regiao);
    raiz.append(&linha_regiao);

    let linha_idioma = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let rotulo_idioma = gtk::Label::new(Some("Idioma:"));
    rotulo_idioma.set_xalign(0.0);
    rotulo_idioma.set_width_chars(10);
    linha_idioma.append(&rotulo_idioma);
    let dropdown_idioma = gtk::DropDown::from_strings(&["Carregando…"]);
    dropdown_idioma.set_hexpand(true);
    linha_idioma.append(&dropdown_idioma);
    raiz.append(&linha_idioma);

    let status = gtk::Label::new(None);
    status.add_css_class("meta");
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.set_visible(false);
    raiz.append(&status);

    let botoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    botoes.set_halign(gtk::Align::End);
    let salvar = gtk::Button::with_label("Salvar região/idioma");
    salvar.add_css_class("suggested-action");
    botoes.append(&salvar);
    raiz.append(&botoes);

    raiz.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    // --- Inscrições e dados ---
    let sec_dados = gtk::Label::new(Some("Inscrições e dados"));
    sec_dados.add_css_class("heading");
    sec_dados.set_xalign(0.0);
    raiz.append(&sec_dados);

    let linha_dados = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    linha_dados.set_homogeneous(true);
    let gerenciar = gtk::Button::with_label("Gerenciar inscrições");
    let abrir_pasta = gtk::Button::with_label("Abrir pasta de configuração");
    linha_dados.append(&gerenciar);
    linha_dados.append(&abrir_pasta);
    raiz.append(&linha_dados);

    let sender_gerenciar = sender.clone();
    gerenciar.connect_clicked(move |_| {
        let _ = sender_gerenciar
            .input_sender()
            .send(Mensagem::GerenciarInscricoes);
    });
    abrir_pasta.connect_clicked(move |_| {
        let caminho = crate::configuracao::caminho_configuracao();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
            let _ = std::process::Command::new("xdg-open").arg(pai).spawn();
        }
    });

    raiz.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    // --- Ajuda e diagnóstico ---
    let sec_ajuda = gtk::Label::new(Some("Ajuda e diagnóstico"));
    sec_ajuda.add_css_class("heading");
    sec_ajuda.set_xalign(0.0);
    raiz.append(&sec_ajuda);

    let lista_ajuda = gtk::Grid::new();
    lista_ajuda.set_column_homogeneous(true);
    lista_ajuda.set_column_spacing(8);
    lista_ajuda.set_row_spacing(8);
    lista_ajuda.set_hexpand(true);

    let uso_api = item_ajuda(
        "dialog-information-symbolic",
        "Uso da API",
        "Consumo estimado da API do YouTube nesta sessão e cota diária.",
    );
    let diagnostico = item_ajuda(
        "system-search-symbolic",
        "Diagnóstico",
        "Verifica yt-dlp, mpv, curl, API, caminhos e ambiente gráfico.",
    );
    let atalhos = item_ajuda(
        "input-keyboard-symbolic",
        "Atalhos",
        "Lista as teclas de reprodução, busca e navegação.",
    );
    let atualizar = item_ajuda(
        "software-update-available-symbolic",
        "Como atualizar",
        "Passos para atualizar o código e recompilar o RustTube.",
    );
    let sobre = item_ajuda(
        "help-about-symbolic",
        "Sobre",
        "Versão, licença e links do projeto.",
    );
    for (indice, b) in [&uso_api, &diagnostico, &atalhos, &atualizar, &sobre]
        .into_iter()
        .enumerate()
    {
        lista_ajuda.attach(b, (indice % 2) as i32, (indice / 2) as i32, 1, 1);
    }
    raiz.append(&lista_ajuda);

    let sender_uso = sender.clone();
    uso_api.connect_clicked(move |_| {
        let _ = sender_uso.input_sender().send(Mensagem::MostrarUsoApi);
    });
    let sender_diagnostico = sender.clone();
    diagnostico.connect_clicked(move |_| {
        let _ = sender_diagnostico
            .input_sender()
            .send(Mensagem::MostrarDiagnostico);
    });
    let janela_atalhos = janela.clone();
    atalhos.connect_clicked(move |_| mostrar_atalhos(&janela_atalhos));
    let sender_atualizar = sender.clone();
    atualizar.connect_clicked(move |_| {
        let _ = sender_atualizar
            .input_sender()
            .send(Mensagem::BuscarAtualizacao);
    });
    let janela_sobre = janela.clone();
    sobre.connect_clicked(move |_| mostrar_sobre(&janela_sobre));

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());

    let rodape = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    rodape.set_halign(gtk::Align::End);
    rodape.set_margin_start(14);
    rodape.set_margin_end(14);
    rodape.set_margin_bottom(12);
    rodape.set_margin_top(4);
    rodape.append(&fechar);

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_vexpand(true);
    rolagem.set_hexpand(true);
    rolagem.set_child(Some(&raiz));

    let externo = gtk::Box::new(gtk::Orientation::Vertical, 0);
    externo.append(&rolagem);
    externo.append(&rodape);
    dialogo.set_child(Some(&externo));

    let regiao_atual = regiao_atual.to_string();
    let idioma_atual = idioma_atual.to_string();
    let regioes_ids: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let idiomas_ids: std::rc::Rc<std::cell::RefCell<Vec<String>>> =
        std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));

    let sender_salvar = sender.clone();
    let status_salvar = status.clone();
    let dropdown_regiao_salvar = dropdown_regiao.clone();
    let dropdown_idioma_salvar = dropdown_idioma.clone();
    let regioes_ids_salvar = regioes_ids.clone();
    let idiomas_ids_salvar = idiomas_ids.clone();
    salvar.connect_clicked(move |_| {
        let regiao = regioes_ids_salvar
            .borrow()
            .get(dropdown_regiao_salvar.selected() as usize)
            .cloned()
            .unwrap_or_else(|| "BR".to_string());
        let idioma = idiomas_ids_salvar
            .borrow()
            .get(dropdown_idioma_salvar.selected() as usize)
            .cloned()
            .unwrap_or_else(|| "pt-BR".to_string());
        let _ = sender_salvar
            .input_sender()
            .send(Mensagem::DefinirRegiaoIdioma { regiao, idioma });
        status_salvar.set_text("Preferências salvas.");
        status_salvar.set_visible(true);
    });

    // Carrega regiões/idiomas em segundo plano.
    let status_async = status.clone();
    let dropdown_regiao_async = dropdown_regiao.clone();
    let dropdown_idioma_async = dropdown_idioma.clone();
    let regioes_ids_async = regioes_ids.clone();
    let idiomas_ids_async = idiomas_ids.clone();
    let regiao_sel = regiao_atual.clone();
    let idioma_sel = idioma_atual.clone();
    gtk::glib::spawn_future_local(async move {
        status_async.set_text("Carregando regiões e idiomas…");
        status_async.set_visible(true);
        let (regioes, idiomas) =
            gtk::gio::spawn_blocking(|| (youtube::regioes(), youtube::idiomas()))
                .await
                .unwrap_or((Err(Erro::ChaveApiAusente), Err(Erro::ChaveApiAusente)));

        match regioes {
            Ok(lista) if !lista.is_empty() => {
                let nomes: Vec<String> = lista
                    .iter()
                    .map(|item| format!("{} ({})", item.nome, item.codigo))
                    .collect();
                let ids: Vec<String> = lista.into_iter().map(|item| item.codigo).collect();
                let refs: Vec<&str> = nomes.iter().map(String::as_str).collect();
                dropdown_regiao_async.set_model(Some(&gtk::StringList::new(&refs)));
                let indice = ids
                    .iter()
                    .position(|id| id.eq_ignore_ascii_case(&regiao_sel))
                    .unwrap_or(0);
                dropdown_regiao_async.set_selected(indice as u32);
                *regioes_ids_async.borrow_mut() = ids;
            }
            _ => {
                let fallback = vec![regiao_sel.clone()];
                let refs: Vec<&str> = fallback.iter().map(String::as_str).collect();
                dropdown_regiao_async.set_model(Some(&gtk::StringList::new(&refs)));
                *regioes_ids_async.borrow_mut() = fallback;
            }
        }

        match idiomas {
            Ok(lista) if !lista.is_empty() => {
                let nomes: Vec<String> = lista
                    .iter()
                    .map(|item| format!("{} ({})", item.nome, item.codigo))
                    .collect();
                let ids: Vec<String> = lista.into_iter().map(|item| item.codigo).collect();
                let refs: Vec<&str> = nomes.iter().map(String::as_str).collect();
                dropdown_idioma_async.set_model(Some(&gtk::StringList::new(&refs)));
                let indice = ids
                    .iter()
                    .position(|id| id.eq_ignore_ascii_case(&idioma_sel))
                    .unwrap_or(0);
                dropdown_idioma_async.set_selected(indice as u32);
                *idiomas_ids_async.borrow_mut() = ids;
            }
            _ => {
                let fallback = vec![idioma_sel.clone()];
                let refs: Vec<&str> = fallback.iter().map(String::as_str).collect();
                dropdown_idioma_async.set_model(Some(&gtk::StringList::new(&refs)));
                *idiomas_ids_async.borrow_mut() = fallback;
            }
        }

        status_async.set_text("");
        status_async.set_visible(false);
    });

    dialogo.present();
}

/// Monta um item da seção "Ajuda e diagnóstico" com ícone, título e descrição.
fn item_ajuda(icone: &str, titulo: &str, descricao: &str) -> gtk::Button {
    let botao = gtk::Button::new();
    botao.add_css_class("ajuda-item");
    botao.set_hexpand(true);
    botao.set_halign(gtk::Align::Fill);
    botao.set_cursor_from_name(Some("pointer"));

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    caixa.set_hexpand(true);

    let imagem = gtk::Image::from_icon_name(icone);
    imagem.set_pixel_size(20);
    imagem.add_css_class("ajuda-icone");
    imagem.set_valign(gtk::Align::Center);
    caixa.append(&imagem);

    let textos = gtk::Box::new(gtk::Orientation::Vertical, 2);
    textos.set_hexpand(true);

    let rotulo = gtk::Label::new(Some(titulo));
    rotulo.add_css_class("ajuda-titulo");
    rotulo.set_xalign(0.0);

    let descricao_label = gtk::Label::new(Some(descricao));
    descricao_label.add_css_class("ajuda-descricao");
    descricao_label.set_xalign(0.0);
    descricao_label.set_wrap(true);

    textos.append(&rotulo);
    textos.append(&descricao_label);
    caixa.append(&textos);
    botao.set_child(Some(&caixa));
    botao
}

/// Cria uma caixa informativa com pares título/valor.
fn caixa_info(linhas: &[(&str, &str)]) -> gtk::Box {
    let caixa = gtk::Box::new(gtk::Orientation::Vertical, 8);
    caixa.add_css_class("info-caixa");
    caixa.set_hexpand(true);

    for (titulo, valor) in linhas {
        let linha = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let rotulo = gtk::Label::new(Some(titulo));
        rotulo.add_css_class("info-titulo");
        rotulo.set_xalign(0.0);
        let texto = gtk::Label::new(Some(valor));
        texto.add_css_class("info-linha");
        texto.set_xalign(0.0);
        texto.set_wrap(true);
        texto.set_selectable(true);
        linha.append(&rotulo);
        linha.append(&texto);
        caixa.append(&linha);
    }

    caixa
}

fn janela_dialogo(
    janela: &gtk::ApplicationWindow,
    titulo: &str,
    largura: i32,
    altura: i32,
) -> gtk::Window {
    let dialogo = gtk::Window::builder()
        .transient_for(janela)
        .modal(true)
        .title(titulo)
        .default_width(largura)
        .default_height(altura)
        .build();
    dialogo.add_css_class("janela");
    dialogo.set_destroy_with_parent(true);
    dialogo
}

/// Mostra o consumo estimado da API do YouTube nesta sessão.
pub(super) fn mostrar_uso_api(janela: &gtk::ApplicationWindow) {
    let dialogo = janela_dialogo(janela, "Uso da API do YouTube", 480, 360);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

    let titulo = gtk::Label::new(Some("Uso da API do YouTube"));
    titulo.add_css_class("titulo-dialogo");
    titulo.set_xalign(0.0);
    raiz.append(&titulo);

    let estado = if youtube::configurada() {
        "Chave da API configurada — dados públicos, sem OAuth."
    } else {
        "Chave da API não configurada — a busca usa o yt-dlp como alternativa."
    };
    let dica = gtk::Label::new(Some(estado));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    let uso = youtube::uso_api();
    let buscas = format!(
        "{} de 100 buscas/dia (bucket próprio do search.list)",
        uso.buscas
    );
    let detalhes = format!(
        "{} chamada(s) a videos.list nesta sessão",
        uso.detalhes_videos
    );
    let listagens = format!("{} outras listagens nesta sessão", uso.listagens);
    raiz.append(&caixa_info(&[
        ("Buscas (search.list)", buscas.as_str()),
        ("Detalhes de vídeos (videos.list)", detalhes.as_str()),
        ("Outras listagens", listagens.as_str()),
    ]));

    let notas = gtk::Label::new(Some(
        "Os contadores são estimados apenas desta sessão. Se a API falhar ou a cota acabar, a busca recorre ao yt-dlp.",
    ));
    notas.add_css_class("meta");
    notas.set_xalign(0.0);
    notas.set_wrap(true);
    raiz.append(&notas);

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    fechar.set_halign(gtk::Align::End);
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());
    raiz.append(&fechar);

    dialogo.set_default_widget(Some(&fechar));
    dialogo.set_child(Some(&raiz));
    dialogo.present();
}

/// Mostra as instruções para atualizar o RustTube pelo código-fonte.
pub(super) fn mostrar_como_atualizar(janela: &gtk::ApplicationWindow) {
    let dialogo = janela_dialogo(janela, "Como atualizar", 500, 400);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

    let titulo = gtk::Label::new(Some("Como atualizar"));
    titulo.add_css_class("titulo-dialogo");
    titulo.set_xalign(0.0);
    raiz.append(&titulo);

    let dica = gtk::Label::new(Some(
        "O RustTube é distribuído pelo código-fonte. Para atualizar, execute os passos abaixo no diretório do repositório.",
    ));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    raiz.append(&caixa_info(&[
        ("1. Atualize o código", "git pull"),
        ("2. Recompile", "cargo build --release"),
        (
            "3. Reinicie o app",
            "Feche o RustTube e abra novamente:\n./target/release/rusttube interface",
        ),
    ]));

    let nota = gtk::Label::new(Some(
        "No terminal, `rusttube atualizar` mostra estas mesmas instruções. Alterações locais não commitadas podem precisar de `git stash` antes do `git pull`.",
    ));
    nota.add_css_class("meta");
    nota.set_xalign(0.0);
    nota.set_wrap(true);
    raiz.append(&nota);

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    fechar.set_halign(gtk::Align::End);
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());
    raiz.append(&fechar);

    dialogo.set_default_widget(Some(&fechar));
    dialogo.set_child(Some(&raiz));
    dialogo.present();
}

/// Mostra o relatório de diagnóstico (dependências e ambiente) em um diálogo.
pub(super) fn mostrar_diagnostico(janela: &gtk::ApplicationWindow) {
    let dialogo = janela_dialogo(janela, "Diagnóstico", 680, 520);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

    let titulo = gtk::Label::new(Some("Diagnóstico"));
    titulo.add_css_class("titulo-dialogo");
    titulo.set_xalign(0.0);
    raiz.append(&titulo);

    let dica = gtk::Label::new(Some(
        "Dependências externas, API do YouTube, caminhos e ambiente detectados.",
    ));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    let relatorio = gtk::Label::new(Some(
        "Coletando informações do ambiente… (pode levar alguns segundos)",
    ));
    relatorio.add_css_class("diagnostico-texto");
    relatorio.set_xalign(0.0);
    relatorio.set_yalign(0.0);
    relatorio.set_wrap(true);
    relatorio.set_selectable(true);
    relatorio.set_hexpand(true);
    relatorio.set_margin_all(8);

    let caixa_relatorio = gtk::Box::new(gtk::Orientation::Vertical, 0);
    caixa_relatorio.add_css_class("caixa-diagnostico");
    caixa_relatorio.set_hexpand(true);
    caixa_relatorio.append(&relatorio);

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_vexpand(true);
    rolagem.set_hexpand(true);
    rolagem.set_child(Some(&caixa_relatorio));
    raiz.append(&rolagem);

    let botoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let status = gtk::Label::new(None);
    status.add_css_class("meta");
    status.set_xalign(0.0);
    status.set_hexpand(true);
    botoes.append(&status);

    let copiar = gtk::Button::with_label("Copiar");
    copiar.set_sensitive(false);
    botoes.append(&copiar);

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    botoes.append(&fechar);
    raiz.append(&botoes);

    let rotulo_copiar = relatorio.clone();
    let status_copiar = status.clone();
    copiar.connect_clicked(move |_| {
        let texto = rotulo_copiar.text();
        if let Some(tela) = gtk::gdk::Display::default() {
            tela.clipboard().set_text(texto.as_str());
            status_copiar.set_text("Relatório copiado.");
        }
    });
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());

    let rotulo_async = relatorio.clone();
    let copiar_async = copiar.clone();
    gtk::glib::spawn_future_local(async move {
        let texto = gtk::gio::spawn_blocking(crate::diagnostico::relatorio)
            .await
            .unwrap_or_else(|_| "Não foi possível gerar o relatório.".to_string());
        rotulo_async.set_text(&texto);
        copiar_async.set_sensitive(true);
    });

    dialogo.set_default_widget(Some(&fechar));
    dialogo.set_child(Some(&raiz));
    dialogo.present();
}

/// Mostra o diálogo de escolha de idioma/faixa de legenda.
pub(super) fn mostrar_legendas(
    janela: &gtk::ApplicationWindow,
    legendas: &[ytdlp::LegendaIdioma],
    idioma_atual: Option<&str>,
    sender: &ComponentSender<JanelaPrincipal>,
) {
    let dialogo = janela_dialogo(janela, "Legendas", 480, 520);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

    let titulo = gtk::Label::new(Some("Legendas/CC"));
    titulo.add_css_class("titulo-dialogo");
    titulo.set_xalign(0.0);
    raiz.append(&titulo);

    let dica = gtk::Label::new(Some(
        "Escolha o idioma ou faixa de legenda para o vídeo atual. \
         A escolha fica salva para os próximos vídeos.",
    ));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    let lista = gtk::Box::new(gtk::Orientation::Vertical, 6);
    lista.set_hexpand(true);

    let adicionar_opcao =
        |rotulo: &str, detalhe: &str, selecionado: bool, idioma: Option<String>| {
            let botao = gtk::Button::new();
            botao.add_css_class("legenda-item");
            if selecionado {
                botao.add_css_class("legenda-selecionada");
            }

            let caixa = gtk::Box::new(gtk::Orientation::Vertical, 2);
            caixa.set_margin_all(8);

            let linha = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            if selecionado {
                let check = gtk::Image::from_icon_name("object-select-symbolic");
                check.set_pixel_size(14);
                linha.append(&check);
            }
            let nome = gtk::Label::new(Some(rotulo));
            nome.add_css_class("legenda-nome");
            nome.set_xalign(0.0);
            nome.set_hexpand(true);
            nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
            linha.append(&nome);
            caixa.append(&linha);

            let meta = gtk::Label::new(Some(detalhe));
            meta.add_css_class("meta");
            meta.set_xalign(0.0);
            meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
            caixa.append(&meta);

            botao.set_child(Some(&caixa));

            let dialogo_escolha = dialogo.clone();
            let sender_escolha = sender.clone();
            botao.connect_clicked(move |_| {
                let _ = sender_escolha
                    .input_sender()
                    .send(Mensagem::DefinirIdiomaLegenda(idioma.clone()));
                dialogo_escolha.close();
            });

            lista.append(&botao);
        };

    adicionar_opcao(
        "Automático (preferir português)",
        "Português manual, depois automático, depois inglês",
        idioma_atual.is_none(),
        None,
    );

    for legenda in legendas {
        let tipo = if legenda.automatica {
            "automática"
        } else {
            "manual"
        };
        adicionar_opcao(
            &legenda.rotulo(),
            &format!("Faixa {tipo} • código {}", legenda.codigo),
            idioma_atual == Some(legenda.codigo.as_str()),
            Some(legenda.codigo.clone()),
        );
    }

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_vexpand(true);
    rolagem.set_child(Some(&lista));
    raiz.append(&rolagem);

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    fechar.set_halign(gtk::Align::End);
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());
    raiz.append(&fechar);

    dialogo.set_default_widget(Some(&fechar));
    dialogo.set_child(Some(&raiz));
    dialogo.present();
}

/// Pergunta se o vídeo deve continuar da posição salva ou começar do início.
pub(super) fn mostrar_retomar_video(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
    url: String,
    titulo: String,
    canal: Option<String>,
    segundos: u64,
) {
    let dialogo = janela_dialogo(janela, "Retomar vídeo", 460, 220);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

    let cabecalho = gtk::Label::new(Some("Retomar vídeo?"));
    cabecalho.add_css_class("titulo-dialogo");
    cabecalho.set_xalign(0.0);
    raiz.append(&cabecalho);

    let nome = gtk::Label::new(Some(&titulo));
    nome.add_css_class("titulo-video");
    nome.set_xalign(0.0);
    nome.set_wrap(true);
    nome.set_lines(2);
    nome.set_ellipsize(gtk::pango::EllipsizeMode::End);
    raiz.append(&nome);

    let dica = gtk::Label::new(Some(&format!(
        "Você parou em {}. Deseja continuar de onde parou ou começar do início?",
        formato::duracao(Some(segundos))
    )));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    raiz.append(&dica);

    let acoes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    acoes.set_halign(gtk::Align::End);
    acoes.set_vexpand(true);
    acoes.set_valign(gtk::Align::End);

    let inicio = gtk::Button::with_label("Começar do início");
    inicio.add_css_class("flat");
    let dialogo_inicio = dialogo.clone();
    let sender_inicio = sender.clone();
    let url_inicio = url.clone();
    let titulo_inicio = titulo.clone();
    let canal_inicio = canal.clone();
    inicio.connect_clicked(move |_| {
        let _ = sender_inicio.input_sender().send(Mensagem::IniciarVideo {
            url: url_inicio.clone(),
            titulo: titulo_inicio.clone(),
            canal: canal_inicio.clone(),
            inicio: None,
            tentativa: 0,
        });
        dialogo_inicio.close();
    });

    let continuar = gtk::Button::with_label(&format!(
        "Continuar de {}",
        formato::duracao(Some(segundos))
    ));
    continuar.add_css_class("suggested-action");
    let dialogo_continuar = dialogo.clone();
    let sender_continuar = sender.clone();
    continuar.connect_clicked(move |_| {
        let _ = sender_continuar
            .input_sender()
            .send(Mensagem::IniciarVideo {
                url: url.clone(),
                titulo: titulo.clone(),
                canal: canal.clone(),
                inicio: Some(segundos as f64),
                tentativa: 0,
            });
        dialogo_continuar.close();
    });

    acoes.append(&inicio);
    acoes.append(&continuar);
    raiz.append(&acoes);

    dialogo.set_default_widget(Some(&continuar));
    dialogo.set_child(Some(&raiz));
    dialogo.present();
}

/// Mostra a janela "Sobre" nativa do libadwaita.
pub(super) fn mostrar_sobre(janela: &gtk::ApplicationWindow) {
    let sobre = adw::AboutWindow::builder()
        .transient_for(janela)
        .modal(true)
        .application_name("RustTube")
        .application_icon("rusttube")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("RustTube contributors")
        .developers(vec!["Gabriel"])
        .comments("Player de YouTube leve para Linux")
        .copyright("© 2026 RustTube contributors")
        .website("https://github.com/usergabrielXXX/RustTube")
        .issue_url("https://github.com/usergabrielXXX/RustTube/issues")
        .license_type(gtk::License::MitX11)
        .build();
    sobre.present();
}

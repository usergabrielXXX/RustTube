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
        .default_width(520)
        .default_height(420)
        .build();
    dialogo.add_css_class("janela");
    dialogo.set_destroy_with_parent(true);

    let raiz = gtk::Box::new(gtk::Orientation::Vertical, 12);
    raiz.set_margin_all(18);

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

    let grade_ajuda = gtk::FlowBox::new();
    grade_ajuda.set_selection_mode(gtk::SelectionMode::None);
    grade_ajuda.set_max_children_per_line(3);
    grade_ajuda.set_min_children_per_line(2);
    grade_ajuda.set_column_spacing(8);
    grade_ajuda.set_row_spacing(8);

    let uso_api = gtk::Button::with_label("Uso da API");
    let atalhos = gtk::Button::with_label("Atalhos");
    let sobre = gtk::Button::with_label("Sobre");
    let atualizar = gtk::Button::with_label("Como atualizar");
    for b in [&uso_api, &atalhos, &sobre, &atualizar] {
        b.add_css_class("flat");
        grade_ajuda.insert(b, -1);
    }
    raiz.append(&grade_ajuda);

    let sender_uso = sender.clone();
    uso_api.connect_clicked(move |_| {
        let _ = sender_uso.input_sender().send(Mensagem::MostrarUsoApi);
    });
    let janela_atalhos = janela.clone();
    atalhos.connect_clicked(move |_| mostrar_atalhos(&janela_atalhos));
    let janela_sobre = janela.clone();
    sobre.connect_clicked(move |_| mostrar_sobre(&janela_sobre));
    let sender_atualizar = sender.clone();
    atualizar.connect_clicked(move |_| {
        let _ = sender_atualizar
            .input_sender()
            .send(Mensagem::BuscarAtualizacao);
    });

    let fechar = gtk::Button::with_label("Fechar");
    fechar.add_css_class("flat");
    fechar.set_halign(gtk::Align::End);
    let dialogo_fechar = dialogo.clone();
    fechar.connect_clicked(move |_| dialogo_fechar.close());
    raiz.append(&fechar);

    dialogo.set_child(Some(&raiz));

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
    });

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

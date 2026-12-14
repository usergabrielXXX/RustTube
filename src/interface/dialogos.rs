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

// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread;
use std::time::Duration;

use relm4::adw;
use relm4::gtk;
use relm4::gtk::gio;
use relm4::gtk::gio::prelude::*;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::erro::Erro;
use crate::player::EventoPlayer;
use crate::video::VideoResumo;
use crate::{
    atualizacao, biblioteca, fonte, formato, player, sponsorblock, sugestoes, youtube, ytdlp,
};

const ESTILO: &str = include_str!("../gui/relm4/estilo.css");

#[derive(Clone, Debug)]
enum Consulta {
    Tendencias,
    Busca(String),
}

/// Item exibido no dropdown de sugestões da busca.
#[derive(Clone, Debug, PartialEq)]
enum Sugestao {
    Recente(String),
    Remota(String),
}

impl Sugestao {
    fn texto(&self) -> &str {
        match self {
            Sugestao::Recente(texto) | Sugestao::Remota(texto) => texto,
        }
    }
}

/// Widgets do dropdown de sugestões, criados junto com o topo.
struct BuscaWidgets {
    entrada: gtk::Entry,
    popover: gtk::Popover,
    lista: gtk::ListBox,
    textos: Rc<RefCell<Vec<String>>>,
}

struct JanelaPrincipal {
    /// Texto que descreve a lista atual (tendências ou busca).
    cabecalho: String,
    /// Evita que uma resposta antiga sobrescreva uma busca mais recente.
    geracao: u64,
    topo: gtk::CenterBox,
    /// Modelo por trás da grade (itens são `BoxedAnyObject` com `VideoResumo`).
    modelo: gio::ListStore,
    rolagem: gtk::ScrolledWindow,
    estado: gtk::Label,
    filtros: gtk::Box,
    coluna_direita: gtk::Box,
    titulo_lateral: gtk::Label,
    lista_lateral: gtk::Box,
    /// Layout de "assistindo": player à esquerda e lista à direita.
    modo_player: bool,
    barra: BarraPlayer,
    /// ID do vídeo atual, usado pelo SponsorBlock.
    video_atual: Option<String>,
    /// Canal do vídeo atual.
    canal_atual: Option<String>,
    /// Segmentos SponsorBlock do vídeo atual.
    segmentos: Vec<sponsorblock::Segmento>,
    /// Posição do último salto automático, para evitar laço de seek.
    ultimo_salto: Option<f64>,
    /// Janela principal (necessária para calcular geometria do embed).
    janela: gtk::ApplicationWindow,
    /// Área onde o mpv é embutido (X11).
    area_video: gtk::DrawingArea,
    /// Revelador do vídeo embutido.
    revelador_video: gtk::Revealer,
    /// Janela X11 filha usada pelo mpv.
    video_embutido: Option<crate::embutido::JanelaVideo>,
    /// Volume atual conhecido (0-100).
    volume_atual: f64,
    /// Volume para restaurar ao sair do mudo.
    volume_antes_mudo: f64,
    /// Habilita o pulo automático de trechos SponsorBlock.
    sponsorblock_ativo: bool,
    /// Consulta atual (para paginação).
    consulta: Consulta,
    /// Token da próxima página da API, quando houver.
    proxima_pagina: Option<String>,
    /// Vídeos já carregados na lista atual.
    videos: Vec<VideoResumo>,
    /// Botão "Carregar mais".
    botao_mais: gtk::Button,
    /// Evita disparar várias cargas por rolagem.
    carregando_mais: bool,
    ordem_busca: String,
    duracao_busca: String,
    ao_vivo_busca: bool,
    fila: Vec<VideoResumo>,
    regiao: String,
    idioma: String,
    posicao_rolagem: f64,
    /// Avança sozinho para o próximo vídeo da fila ao terminar.
    autoplay_ativo: bool,
    /// Qualidade preferida do vídeo (`auto`, `720`, `480`, `360`, `1080`, `best`).
    qualidade: String,
    /// Velocidade de reprodução (0,25x a 3x).
    velocidade: f64,
    /// Repetir o vídeo atual ao terminar.
    repetir: bool,
    /// Campo de busca, usado para preencher a sugestão aceita.
    entrada_busca: gtk::Entry,
    /// Dropdown de sugestões ancorado à caixa de busca.
    sugestoes_popover: gtk::Popover,
    sugestoes_lista: gtk::ListBox,
    /// Textos das linhas visíveis, compartilhados com o handler de teclado.
    sugestoes_textos: Rc<RefCell<Vec<String>>>,
    /// Itens atualmente exibidos no dropdown.
    sugestoes: Vec<Sugestao>,
    /// Descarta respostas antigas do autocomplete.
    geracao_sugestoes: u64,
    /// Texto sendo aplicado por uma sugestão aceita (suprime o `changed`).
    texto_suprimido: Option<String>,
    /// Requisição de autocomplete agendada no loop principal.
    debounce_sugestoes: Rc<Cell<Option<gtk::glib::SourceId>>>,
    /// Camada de toasts do libadwaita para avisos curtos.
    toasts: adw::ToastOverlay,
}

struct Widgets {
    topo: gtk::CenterBox,
    modelo: gio::ListStore,
    rolagem: gtk::ScrolledWindow,
    estado: gtk::Label,
    filtros: gtk::Box,
    area_video: gtk::DrawingArea,
    revelador_video: gtk::Revealer,
    botao_mais: gtk::Button,
    coluna_direita: gtk::Box,
    titulo_lateral: gtk::Label,
    lista_lateral: gtk::Box,
    entrada_busca: gtk::Entry,
    sugestoes_popover: gtk::Popover,
    sugestoes_lista: gtk::ListBox,
    sugestoes_textos: Rc<RefCell<Vec<String>>>,
    toasts: adw::ToastOverlay,
}

/// Barra de reprodução na base da janela.
struct BarraPlayer {
    revelador: gtk::Revealer,
    icone_pausa: gtk::Image,
    escala: gtk::Scale,
    tempo: gtk::Label,
    volume: gtk::Scale,
    icone_volume: gtk::Image,
    autoplay: gtk::ToggleButton,
    icone_tela_cheia: gtk::Image,
    /// Verdadeiro enquanto o usuário arrasta a barra de posição; nesse
    /// intervalo os eventos do mpv não reposicionam o controle.
    ajustando: Rc<Cell<bool>>,
}

#[derive(Debug)]
enum Mensagem {
    Buscar(String),
    /// Texto do campo de busca mudou (dispara o autocomplete).
    TextoBusca(String),
    /// Campo de busca ganhou foco: reabre o dropdown sem nova requisição.
    MostrarSugestoes,
    /// Fecha o dropdown (clique fora, perda de foco ou Esc).
    FecharSugestoes,
    /// Resposta do autocomplete remoto.
    SugestoesRecebidas {
        geracao: u64,
        termo: String,
        sugestoes: Result<Vec<String>, Erro>,
    },
    /// Uma sugestão foi escolhida (clique ou teclado).
    AceitarSugestao(String),
    /// Remove uma busca do histórico local.
    RemoverBuscaRecente(String),
    /// Conta YouTube (OAuth).
    ContaEntrar,
    ContaSair,
    ContaStatus,
    ContaResultado(String),
    CarregarTendencias,
    Resultados {
        geracao: u64,
        videos: Result<(Vec<VideoResumo>, Option<String>), Erro>,
        anexar: bool,
    },
    MiniaturasProntas {
        geracao: u64,
    },
    CarregarMais,
    AbrirVideo {
        url: String,
        titulo: String,
        canal: Option<String>,
    },
    Reproducao {
        titulo: String,
        resultado: Result<(), Erro>,
    },
    AlternarPausa,
    AlternarMudo,
    AlternarAutoplay(bool),
    AlternarTelaCheia,
    AtualizarTelaCheia,
    AjustarVideo,
    AjustarVolume(f64),
    Mover(f64),
    IrPara(f64),
    Volume(f64),
    Parar,
    Controle(Result<(), Erro>),
    Parada(Result<(), Erro>),
    Evento(EventoPlayer),
    SponsorBlock {
        video_id: String,
        segmentos: Vec<sponsorblock::Segmento>,
    },
    AlternarSponsorBlock,
    MostrarHistorico,
    MostrarInscricoes,
    GerenciarInscricoes,
    DefinirFiltroOrdem(String),
    DefinirFiltroDuracao(String),
    DefinirFiltroAoVivo(bool),
    TocarFila,
    AbrirCanal(String),
    TituloCabecalho {
        geracao: u64,
        texto: String,
    },
    DefinirQualidade(String),
    DefinirVelocidade(f64),
    AlternarRepeticao(bool),
    AbrirCanalAtual,
    VoltarLista,
    BuscarAtualizacao,
    ResultadoAtualizacao(Result<Option<String>, Erro>),
}

impl SimpleComponent for JanelaPrincipal {
    type Init = ();
    type Input = Mensagem;
    type Output = ();
    type Root = gtk::ApplicationWindow;
    type Widgets = ();

    fn init_root() -> Self::Root {
        gtk::ApplicationWindow::builder()
            .title("RustTube")
            .default_width(1280)
            .default_height(700)
            .build()
    }

    fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        instalar_estilo();
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        root.add_css_class("janela");
        // Abre maximizado (como o YouTube), mas o gerenciador de janelas
        // continua cuidando de fechar, minimizar e restaurar.
        root.maximize();
        let (widgets, barra) = montar(&root, &sender);

        let prefs = biblioteca::carregar_preferencias();
        let volume_inicial = prefs.volume.unwrap_or(100.0).clamp(0.0, 100.0);
        let sponsor_ativo = prefs.sponsorblock.unwrap_or(true);
        let autoplay_ativo = prefs.autoplay.unwrap_or(true);
        let regiao = prefs.regiao.clone().unwrap_or_else(|| "BR".to_string());
        let idioma = prefs.idioma.clone().unwrap_or_else(|| "pt_BR".to_string());
        let qualidade = normalizar_qualidade(
            &prefs
                .qualidade
                .clone()
                .unwrap_or_else(|| "auto".to_string()),
        )
        .to_string();
        let velocidade = prefs.velocidade.unwrap_or(1.0).clamp(0.25, 3.0);
        let repetir = prefs.repetir.unwrap_or(false);
        barra.volume.set_value(volume_inicial);
        barra.autoplay.set_active(autoplay_ativo);

        let model = JanelaPrincipal {
            cabecalho: "Em alta no Brasil".to_string(),
            geracao: 0,
            topo: widgets.topo,
            modelo: widgets.modelo,
            rolagem: widgets.rolagem,
            estado: widgets.estado,
            filtros: widgets.filtros,
            coluna_direita: widgets.coluna_direita,
            titulo_lateral: widgets.titulo_lateral,
            lista_lateral: widgets.lista_lateral,
            modo_player: false,
            barra,
            video_atual: None,
            canal_atual: None,
            segmentos: Vec::new(),
            ultimo_salto: None,
            janela: root.clone(),
            area_video: widgets.area_video,
            revelador_video: widgets.revelador_video,
            video_embutido: None,
            volume_atual: volume_inicial,
            volume_antes_mudo: if volume_inicial > 0.0 {
                volume_inicial
            } else {
                100.0
            },
            sponsorblock_ativo: sponsor_ativo,
            consulta: Consulta::Tendencias,
            proxima_pagina: None,
            videos: Vec::new(),
            botao_mais: widgets.botao_mais,
            carregando_mais: false,
            ordem_busca: "relevance".to_string(),
            duracao_busca: "any".to_string(),
            ao_vivo_busca: false,
            fila: Vec::new(),
            regiao,
            idioma,
            posicao_rolagem: 0.0,
            autoplay_ativo,
            qualidade,
            velocidade,
            repetir,
            entrada_busca: widgets.entrada_busca,
            sugestoes_popover: widgets.sugestoes_popover,
            sugestoes_lista: widgets.sugestoes_lista,
            sugestoes_textos: widgets.sugestoes_textos,
            sugestoes: Vec::new(),
            geracao_sugestoes: 0,
            texto_suprimido: None,
            debounce_sugestoes: Rc::new(Cell::new(None)),
            toasts: widgets.toasts,
        };

        // Fecha as sugestões quando a janela perde o foco (autohide desligado).
        let sender_ativo = sender.clone();
        model
            .janela
            .connect_notify_local(Some("is-active"), move |janela, _| {
                if !janela.is_active() {
                    sender_ativo.input(Mensagem::FecharSugestoes);
                }
            });

        // Mantém ícone e layout sincronizados com a tela cheia (inclusive F11).
        let sender_fs = sender.clone();
        model
            .janela
            .connect_notify_local(Some("fullscreened"), move |_, _| {
                sender_fs.input(Mensagem::AtualizarTelaCheia);
            });

        // Redimensionar a janela também reposiciona a área do vídeo embutido.
        let sender_largura = sender.clone();
        model
            .area_video
            .connect_notify_local(Some("width"), move |_, _| {
                sender_largura.input(Mensagem::AjustarVideo);
            });
        let sender_altura = sender.clone();
        model
            .area_video
            .connect_notify_local(Some("height"), move |_, _| {
                sender_altura.input(Mensagem::AjustarVideo);
            });

        let sender_eventos = sender.clone();
        player::iniciar_observador(move |evento| {
            sender_eventos.input(Mensagem::Evento(evento));
        });

        sender.input(Mensagem::CarregarTendencias);

        ComponentParts { model, widgets: () }
    }

    fn update(&mut self, mensagem: Self::Input, sender: ComponentSender<Self>) {
        match mensagem {
            Mensagem::Buscar(termo) => {
                self.limpar_sugestoes();
                let termo = termo.trim().to_string();

                if termo.is_empty() {
                    self.carregar_tendencias(&sender);
                } else {
                    self.carregar_busca(termo, &sender);
                }
            }
            Mensagem::MostrarSugestoes => {
                if !self.sugestoes.is_empty() {
                    // A lista já corresponde ao texto atual: só reabre.
                    self.sugestoes_popover.popup();
                    return;
                }
                let termo = self.entrada_busca.text().trim().to_string();
                self.solicitar_sugestoes(termo, &sender);
            }
            Mensagem::FecharSugestoes => {
                // Cancela um autocomplete pendente para o dropdown não reabrir
                // sozinho depois de o usuário fechar ou trocar o foco.
                self.cancelar_debounce();
                self.geracao_sugestoes += 1;
                self.sugestoes_popover.popdown();
            }
            Mensagem::TextoBusca(texto) => {
                // Ao aceitar uma sugestão, o `set_text` emite `changed` duas
                // vezes (vazio e depois o texto final); suprime ambos.
                if let Some(alvo) = self.texto_suprimido.clone() {
                    if texto.trim().is_empty() {
                        return;
                    }
                    self.texto_suprimido = None;
                    if texto.trim() == alvo {
                        return;
                    }
                }

                let termo = texto.trim().to_string();
                self.solicitar_sugestoes(termo, &sender);
            }
            Mensagem::SugestoesRecebidas {
                geracao,
                termo,
                sugestoes,
            } => {
                if geracao != self.geracao_sugestoes {
                    return;
                }
                if self.entrada_busca.text().trim() != termo {
                    return;
                }

                // Falha do endpoint público é silenciosa: mantém os recentes
                // que já estão na tela.
                let Ok(remotas) = sugestoes else {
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

                self.definir_sugestoes(itens, &sender);
            }
            Mensagem::AceitarSugestao(texto) => {
                self.geracao_sugestoes += 1;
                self.limpar_sugestoes();

                if self.entrada_busca.text() != texto {
                    self.texto_suprimido = Some(texto.clone());
                    self.entrada_busca.set_text(&texto);
                    self.entrada_busca.set_position(-1);
                }
                self.carregar_busca(texto, &sender);
            }
            Mensagem::RemoverBuscaRecente(texto) => {
                if let Err(erro) = biblioteca::remover_busca(&texto) {
                    self.mostrar_erro("Falha ao remover busca", &erro);
                    return;
                }

                self.sugestoes
                    .retain(|item| !matches!(item, Sugestao::Recente(t) if t == &texto));
                let itens = self.sugestoes.clone();
                self.definir_sugestoes(itens, &sender);
                self.mostrar_toast("Busca removida do histórico.");
                self.entrada_busca.grab_focus();
            }
            Mensagem::CarregarTendencias => self.carregar_tendencias(&sender),
            Mensagem::ContaEntrar => {
                self.mostrar_toast("Autorizando: abrindo navegador para login do Google...");
                let sender2 = sender.clone();
                std::thread::spawn(move || {
                    use crate::youtube_account::{
                        ContaYoutube, ESCOPO_GERENCIAMENTO, ESCOPO_LEITURA,
                    };
                    let conta = ContaYoutube::novo();
                    let escopos =
                        vec![ESCOPO_GERENCIAMENTO.to_string(), ESCOPO_LEITURA.to_string()];
                    let msg = match conta.entrar(escopos) {
                        Ok(()) => match conta.conta_atual() {
                            Ok(Some(info)) => format!("Conta conectada: {}", info.titulo),
                            Ok(None) => "Login concluído (conta conectada).".to_string(),
                            Err(e) => format!("Login concluído, mas falhou ao ler canal: {e}"),
                        },
                        Err(e) => format!("Falha no login: {e}"),
                    };
                    sender2.input(Mensagem::ContaResultado(msg));
                });
            }
            Mensagem::ContaSair => {
                self.mostrar_toast("Desconectando conta...");
                let sender2 = sender.clone();
                std::thread::spawn(move || {
                    use crate::youtube_account::ContaYoutube;
                    let conta = ContaYoutube::novo();
                    let msg = match conta.sair() {
                        Ok(()) => "Conta desconectada (sessão local removida).".to_string(),
                        Err(e) => format!("Falha ao desconectar: {e}"),
                    };
                    sender2.input(Mensagem::ContaResultado(msg));
                });
            }
            Mensagem::ContaStatus => {
                let sender2 = sender.clone();
                std::thread::spawn(move || {
                    use crate::youtube_account::ContaYoutube;
                    let conta = ContaYoutube::novo();
                    let msg = match conta.conta_atual() {
                        Ok(Some(info)) => format!("Conectado: {} ({})", info.titulo, info.id_canal),
                        Ok(None) => "Nenhuma conta conectada.".to_string(),
                        Err(e) => format!("Erro na conta: {e}"),
                    };
                    sender2.input(Mensagem::ContaResultado(msg));
                });
            }
            Mensagem::ContaResultado(msg) => {
                self.mostrar_toast(&msg);
                self.atualizar_estado(
                    &msg,
                    msg.to_lowercase().contains("falha") || msg.to_lowercase().contains("erro"),
                );
            }
            Mensagem::Resultados {
                geracao,
                videos,
                anexar,
            } => {
                if geracao != self.geracao {
                    return;
                }

                self.carregando_mais = false;
                match videos {
                    Ok((videos, proxima_pagina)) => {
                        self.exibir_resultados(videos, proxima_pagina, anexar, &sender)
                    }
                    Err(erro) => self.mostrar_erro("Não foi possível carregar", &erro),
                }
            }
            Mensagem::MiniaturasProntas { geracao } => {
                if geracao == self.geracao {
                    self.redesenhar_cartoes(&sender);
                }
            }
            Mensagem::CarregarMais => {
                if self.proxima_pagina.is_some() && !self.carregando_mais {
                    self.carregando_mais = true;
                    self.carregar_consulta(true, &sender);
                }
            }
            Mensagem::AbrirVideo { url, titulo, canal } => {
                self.preparar_barra();
                self.atualizar_estado(&format!("Abrindo no mpv: {titulo}"), false);
                self.segmentos.clear();
                self.ultimo_salto = None;
                self.video_atual = sponsorblock::id_de_url(&url);
                self.canal_atual = self
                    .videos
                    .iter()
                    .find(|v| v.url == url)
                    .and_then(|v| v.canal_id.clone());
                let _ = biblioteca::registrar_historico(&VideoResumo {
                    id: self.video_atual.clone().unwrap_or_else(|| url.clone()),
                    titulo: titulo.clone(),
                    canal: canal.clone(),
                    canal_id: self.canal_atual.clone(),
                    duracao_segundos: None,
                    visualizacoes: None,
                    publicado_em: None,
                    ao_vivo: false,
                    url: url.clone(),
                    miniatura: None,
                });

                if let Some(id) = self.video_atual.clone() {
                    let sender_sb = sender.clone();
                    thread::spawn(move || {
                        // Falha de rede não deve impedir a reprodução.
                        let segmentos = sponsorblock::buscar_segmentos(&id).unwrap_or_default();
                        sender_sb.input(Mensagem::SponsorBlock {
                            video_id: id,
                            segmentos,
                        });
                    });
                }

                self.posicao_rolagem = self.rolagem.vadjustment().value();
                // Monta fila com os vídeos seguintes da lista atual.
                if let Some(pos) = self.videos.iter().position(|v| v.url == url) {
                    self.fila = self.videos.iter().skip(pos + 1).cloned().collect();
                }
                let wid = self.preparar_video_embutido();
                self.entrar_modo_player(&sender);

                // Após a animação do revelador, realinha a janela do mpv.
                let sender_ajuste = sender.clone();
                gtk::glib::timeout_add_local_once(Duration::from_millis(250), move || {
                    sender_ajuste.input(Mensagem::AjustarVideo);
                });

                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = match wid {
                        Some(wid) => player::tocar_embutido(&url, wid),
                        None => player::tocar(&url),
                    };
                    sender.input(Mensagem::Reproducao { titulo, resultado });
                });
            }
            Mensagem::Reproducao { titulo, resultado } => match resultado {
                Ok(()) => self.atualizar_estado(&format!("Tocando no mpv: {titulo}"), false),
                Err(erro) => {
                    self.mostrar_erro("Falha ao tocar", &erro);
                    self.revelador_video.set_reveal_child(false);
                    if let Some(video) = &self.video_embutido {
                        video.ocultar();
                    }
                    self.barra.revelador.set_reveal_child(false);
                    self.sair_modo_player();
                }
            },
            Mensagem::AlternarPausa => {
                self.executar_controle(&sender, || player::alternar_pausa().map(|_| ()));
            }
            Mensagem::AlternarAutoplay(ativo) => {
                self.autoplay_ativo = ativo;
                self.salvar_preferencias();
                self.mostrar_toast(if ativo {
                    "Reprodução automática ativada."
                } else {
                    "Reprodução automática desativada."
                });
            }
            Mensagem::AlternarTelaCheia => {
                self.alternar_tela_cheia();
            }
            Mensagem::AtualizarTelaCheia => {
                self.atualizar_tela_cheia(&sender);
            }
            Mensagem::AjustarVideo => {
                if let Some(video) = &self.video_embutido {
                    if self.revelador_video.reveals_child() {
                        video.ajustar(&self.janela, &self.area_video);
                    }
                }
            }
            Mensagem::AlternarMudo => {
                let novo = if self.volume_atual > 0.5 {
                    self.volume_antes_mudo = self.volume_atual;
                    0.0
                } else {
                    if self.volume_antes_mudo <= 0.5 {
                        self.volume_antes_mudo = 100.0;
                    }
                    self.volume_antes_mudo
                };
                self.volume_atual = novo;
                self.barra.volume.set_value(novo);
                self.executar_controle(
                    &sender,
                    move || player::definir_volume(novo.round() as u32),
                );
            }
            Mensagem::AjustarVolume(delta) => {
                let novo = (self.volume_atual + delta).clamp(0.0, 100.0);
                self.volume_atual = novo;
                self.barra.volume.set_value(novo);
                self.executar_controle(
                    &sender,
                    move || player::definir_volume(novo.round() as u32),
                );
            }
            Mensagem::Mover(segundos) => {
                self.executar_controle(&sender, move || player::mover(segundos));
            }
            Mensagem::IrPara(segundos) => {
                self.barra.ajustando.set(false);
                self.executar_controle(&sender, move || player::ir_para(segundos));
            }
            Mensagem::Volume(valor) => {
                let valor = valor.clamp(0.0, 100.0);
                self.volume_atual = valor;
                self.salvar_preferencias();
                let valor_u = valor.round() as u32;
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_volume(valor_u));
                }
            }
            Mensagem::Parar => {
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = player::parar();
                    sender.input(Mensagem::Parada(resultado));
                });
            }
            Mensagem::Controle(resultado) => {
                if let Err(erro) = resultado {
                    self.mostrar_erro("Falha no player", &erro);
                }
            }
            Mensagem::Parada(resultado) => match resultado {
                Ok(()) => {
                    self.barra.ajustando.set(false);
                    self.barra.revelador.set_reveal_child(false);
                    self.revelador_video.set_reveal_child(false);
                    if let Some(video) = &self.video_embutido {
                        video.ocultar();
                    }
                    self.sair_modo_player();
                    self.mostrar_toast("Reprodução parada.");
                }
                Err(erro) => self.mostrar_erro("Falha ao parar", &erro),
            },
            Mensagem::Evento(evento) => match evento {
                EventoPlayer::Estado(estado) => {
                    self.aplicar_estado(&estado);
                    self.verificar_sponsorblock(&estado, &sender);
                }
                EventoPlayer::Fim => {
                    self.barra
                        .icone_pausa
                        .set_icon_name(Some("media-playback-start-symbolic"));

                    let proximo = if self.autoplay_ativo {
                        self.fila.first().cloned()
                    } else {
                        None
                    };

                    if let Some(proximo) = proximo {
                        self.fila.remove(0);
                        sender.input(Mensagem::AbrirVideo {
                            url: proximo.url,
                            titulo: proximo.titulo,
                            canal: proximo.canal,
                        });
                    } else {
                        // Sem próximo vídeo: esconde o embed para não deixar
                        // a janela do mpv vazia e transparente sobre o desktop.
                        self.revelador_video.set_reveal_child(false);
                        if let Some(video) = &self.video_embutido {
                            video.ocultar();
                        }
                        self.barra.revelador.set_reveal_child(false);
                        self.sair_modo_player();
                        self.mostrar_toast("Vídeo concluído.");
                    }
                }
                EventoPlayer::Falha(motivo) => {
                    let dica = ytdlp::dica_para_texto(&motivo)
                        .unwrap_or("Veja ~/.cache/rusttube/mpv.log para detalhes.");
                    self.atualizar_estado(&format!("Falha na reprodução: {motivo}. {dica}"), true);
                    eprintln!("Falha na reprodução: {motivo}");
                }
            },
            Mensagem::SponsorBlock {
                video_id,
                segmentos,
            } => {
                if self.video_atual.as_deref() == Some(video_id.as_str()) {
                    let total = segmentos.len();
                    self.segmentos = segmentos;
                    if total > 0 {
                        let estado = if self.sponsorblock_ativo {
                            "ativo"
                        } else {
                            "desativado"
                        };
                        self.atualizar_estado(
                            &format!("SponsorBlock: {total} trecho(s) encontrado(s) ({estado})."),
                            false,
                        );
                    }
                }
            }
            Mensagem::AlternarSponsorBlock => {
                self.sponsorblock_ativo = !self.sponsorblock_ativo;
                let texto = if self.sponsorblock_ativo {
                    "SponsorBlock ativado."
                } else {
                    "SponsorBlock desativado."
                };
                self.salvar_preferencias();
                self.mostrar_toast(texto);
            }
            Mensagem::MostrarHistorico => {
                self.geracao += 1;
                self.cabecalho = "Histórico".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                let videos = biblioteca::carregar_historico();
                self.exibir_resultados(videos, None, false, &sender);
            }
            Mensagem::MostrarInscricoes => {
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = "Inscrições (RSS)".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.limpar_grade();
                self.videos.clear();
                self.atualizar_estado("Carregando inscrições por RSS…", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = biblioteca::videos_de_inscricoes().map(|v| (v, None));
                    sender.input(Mensagem::Resultados {
                        geracao,
                        videos: resultado,
                        anexar: false,
                    });
                });
            }
            Mensagem::GerenciarInscricoes => {
                let lista = biblioteca::listar_inscricoes();
                if lista.is_empty() {
                    self.atualizar_estado(
                        "Nenhuma inscrição RSS salva. Cole uma URL de canal/feed na busca.",
                        false,
                    );
                } else {
                    self.atualizar_estado(
                        &format!("Inscrições RSS ({}): {}", lista.len(), lista.join(" | ")),
                        false,
                    );
                }
            }
            Mensagem::AbrirCanal(canal_id) => {
                self.geracao += 1;
                let geracao = self.geracao;
                self.cabecalho = "Canal".to_string();
                self.proxima_pagina = None;
                self.botao_mais.set_visible(false);
                self.limpar_grade();
                self.videos.clear();
                self.atualizar_estado("Carregando canal…", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let resultado = (|| {
                        let canais = youtube::canais_por_ids(std::slice::from_ref(&canal_id))?;
                        let canal = canais.first().ok_or_else(|| Erro::RespostaInvalida {
                            programa: "API do YouTube".to_string(),
                            motivo: "canal não encontrado".to_string(),
                        })?;
                        let uploads = canal.uploads_playlist.clone().ok_or_else(|| {
                            Erro::RespostaInvalida {
                                programa: "API do YouTube".to_string(),
                                motivo: "canal sem playlist de uploads".to_string(),
                            }
                        })?;
                        let titulo = format!(
                            "Canal: {} · {}",
                            canal.titulo,
                            formato::inscritos(canal.inscritos)
                        );
                        let videos = youtube::itens_playlist(&uploads, 50)?;
                        Ok::<_, Erro>((titulo, videos))
                    })();
                    match resultado {
                        Ok((titulo, videos)) => {
                            sender.input(Mensagem::TituloCabecalho {
                                geracao,
                                texto: titulo,
                            });
                            sender.input(Mensagem::Resultados {
                                geracao,
                                videos: Ok((videos, None)),
                                anexar: false,
                            });
                        }
                        Err(erro) => {
                            sender.input(Mensagem::Resultados {
                                geracao,
                                videos: Err(erro),
                                anexar: false,
                            });
                        }
                    }
                });
            }
            Mensagem::TituloCabecalho { geracao, texto } => {
                if geracao == self.geracao {
                    self.cabecalho = texto;
                    self.atualizar_titulo_lateral();
                }
            }
            Mensagem::DefinirQualidade(valor) => {
                let qualidade = normalizar_qualidade(&valor);
                if self.qualidade != qualidade {
                    self.qualidade = qualidade.to_string();
                    self.salvar_preferencias();
                }
                self.atualizar_estado(
                    &format!(
                        "Qualidade: {} (aplicada ao próximo vídeo).",
                        rotulo_qualidade(qualidade)
                    ),
                    false,
                );
            }
            Mensagem::DefinirVelocidade(velocidade) => {
                let velocidade = velocidade.clamp(0.25, 3.0);
                self.velocidade = velocidade;
                self.salvar_preferencias();
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_velocidade(velocidade));
                }
                self.atualizar_estado(
                    &format!("Velocidade: {}.", rotulo_velocidade(velocidade)),
                    false,
                );
            }
            Mensagem::AlternarRepeticao(ativa) => {
                self.repetir = ativa;
                self.salvar_preferencias();
                if player::mpv_ativo() {
                    self.executar_controle(&sender, move || player::definir_repeticao(ativa));
                }
                self.atualizar_estado(
                    if ativa {
                        "Repetição ativada."
                    } else {
                        "Repetição desativada."
                    },
                    false,
                );
            }
            Mensagem::DefinirFiltroOrdem(v) => {
                self.ordem_busca = v;
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroDuracao(v) => {
                self.duracao_busca = v;
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::DefinirFiltroAoVivo(v) => {
                self.ao_vivo_busca = v;
                if let Consulta::Busca(t) = &self.consulta.clone() {
                    let t = t.clone();
                    self.carregar_busca(t, &sender);
                }
            }
            Mensagem::TocarFila => {
                if let Some(proximo) = self.fila.first().cloned() {
                    self.fila.remove(0);
                    sender.input(Mensagem::AbrirVideo {
                        url: proximo.url,
                        titulo: proximo.titulo,
                        canal: proximo.canal,
                    });
                } else {
                    self.atualizar_estado("Fila vazia.", false);
                }
            }
            Mensagem::AbrirCanalAtual => {
                if let Some(canal_id) = self.canal_atual.clone() {
                    sender.input(Mensagem::AbrirCanal(canal_id));
                } else {
                    self.atualizar_estado("Canal do vídeo atual indisponível.", false);
                }
            }
            Mensagem::VoltarLista => {
                let pos = self.posicao_rolagem;
                let rolagem = self.rolagem.clone();
                gtk::glib::idle_add_local_once(move || {
                    rolagem.vadjustment().set_value(pos);
                });
            }
            Mensagem::BuscarAtualizacao => {
                self.atualizar_estado("Verificando atualizações no GitHub...", false);
                let sender = sender.clone();
                thread::spawn(move || {
                    let r = match atualizacao::verificar() {
                        Ok(Some(a)) => Ok(Some(format!(
                            "Nova versão {} disponível ({}): {}",
                            a.versao_nova, a.versao_atual, a.url
                        ))),
                        Ok(None) => Ok(None),
                        Err(e) => Err(e),
                    };
                    sender.input(Mensagem::ResultadoAtualizacao(r));
                });
            }
            Mensagem::ResultadoAtualizacao(r) => match r {
                Ok(Some(msg)) => self.atualizar_estado(
                    &format!("{msg} (use `rusttube atualizar --sim` para instalar)"),
                    false,
                ),
                Ok(None) => self.atualizar_estado(
                    &format!("RustTube {} já está atualizado.", env!("CARGO_PKG_VERSION")),
                    false,
                ),
                Err(e) => self.mostrar_erro("Atualização", &e),
            },
        }
    }
}

impl JanelaPrincipal {
    fn carregar_tendencias(&mut self, sender: &ComponentSender<Self>) {
        self.consulta = Consulta::Tendencias;
        self.carregar_consulta(false, sender);
    }

    fn abrir_playlist(&mut self, lista: String, sender: &ComponentSender<Self>) {
        self.geracao += 1;
        let geracao = self.geracao;
        self.cabecalho = format!("Playlist {lista}");
        self.proxima_pagina = None;
        self.botao_mais.set_visible(false);
        self.atualizar_estado("Carregando playlist...", false);
        let sender = sender.clone();
        thread::spawn(move || {
            let resultado = youtube::itens_playlist(&lista, 50).map(|v| (v, None));
            sender.input(Mensagem::Resultados {
                geracao,
                videos: resultado,
                anexar: false,
            });
        });
    }

    fn carregar_busca(&mut self, termo: String, sender: &ComponentSender<Self>) {
        let termo = termo.trim().to_string();
        if let Some(r) = termo
            .strip_prefix("regiao:")
            .or_else(|| termo.strip_prefix("região:"))
        {
            let r = r.trim().to_uppercase();
            if r.len() == 2 {
                self.regiao = r.clone();
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Região definida para {r}."));
                return;
            }
        }
        if let Some(i) = termo.strip_prefix("idioma:") {
            let i = i.trim().to_string();
            if !i.is_empty() {
                self.idioma = i.clone();
                self.salvar_preferencias();
                self.mostrar_toast(&format!("Idioma definido para {i}."));
                return;
            }
        }
        if let Some(url) = termo.strip_prefix("remover:") {
            let url = url.trim();
            match biblioteca::remover_inscricao(url) {
                Ok(()) => self.atualizar_estado("Inscrição removida (se existia).", false),
                Err(e) => self.mostrar_erro("Falha ao remover inscrição", &e),
            }
            return;
        }
        if termo.contains("feeds/videos.xml") {
            match biblioteca::adicionar_inscricao(&termo) {
                Ok(()) => self.atualizar_estado(
                    "Inscrição RSS adicionada. Abra “Inscrições (RSS)” no menu.",
                    false,
                ),
                Err(e) => self.mostrar_erro("Falha ao salvar inscrição", &e),
            }
            return;
        }
        if let Some(id) = termo
            .split("/channel/")
            .nth(1)
            .map(|s| s.split(&['/', '?', '&'][..]).next().unwrap_or(""))
            .filter(|s| s.starts_with("UC"))
        {
            sender.input(Mensagem::AbrirCanal(id.to_string()));
            return;
        }
        if let Some(lista) = extrair_parametro_url(&termo, "list") {
            if lista.starts_with("PL")
                || lista.starts_with("UU")
                || lista.starts_with("OL")
                || lista.starts_with("RD")
                || lista.starts_with("LL")
                || lista.starts_with("FL")
            {
                self.abrir_playlist(lista, sender);
                return;
            }
        }
        if termo.contains("youtube.com/watch")
            || termo.contains("youtu.be/")
            || termo.contains("youtube.com/shorts/")
        {
            if let Some(id) = sponsorblock::id_de_url(&termo) {
                let url = format!("https://www.youtube.com/watch?v={id}");
                sender.input(Mensagem::AbrirVideo {
                    url,
                    titulo: format!("Vídeo {id}"),
                    canal: None,
                });
                return;
            }
        }
        self.consulta = Consulta::Busca(termo.clone());
        let _ = biblioteca::registrar_busca(&termo);
        self.carregar_consulta(false, sender);
    }

    fn carregar_consulta(&mut self, anexar: bool, sender: &ComponentSender<Self>) {
        let consulta = self.consulta.clone();
        let pagina = if anexar {
            self.proxima_pagina.clone()
        } else {
            self.geracao += 1;
            self.proxima_pagina = None;
            self.videos.clear();
            self.limpar_grade();
            self.botao_mais.set_visible(false);
            None
        };

        let geracao = self.geracao;
        self.cabecalho = match &consulta {
            Consulta::Tendencias => "Em alta no Brasil".to_string(),
            Consulta::Busca(termo) => format!("Resultados para “{termo}”"),
        };
        self.atualizar_titulo_lateral();

        if !youtube::configurada() && !matches!(consulta, Consulta::Busca(_)) {
            self.atualizar_estado(
                "A API do YouTube não está configurada; use a busca ou configure a chave.",
                false,
            );
            return;
        }

        self.atualizar_estado(
            &if anexar {
                "Carregando mais vídeos…".to_string()
            } else {
                match &consulta {
                    Consulta::Busca(termo) => format!("Buscando por “{termo}”…"),
                    Consulta::Tendencias => "Carregando vídeos em alta no Brasil…".to_string(),
                }
            },
            false,
        );

        let sender = sender.clone();
        let ordem = self.ordem_busca.clone();
        let duracao = self.duracao_busca.clone();
        let ao_vivo = self.ao_vivo_busca;
        let regiao = self.regiao.clone();
        thread::spawn(move || {
            let resultado = match consulta {
                Consulta::Tendencias => youtube::em_alta_pagina(
                    regiao.as_str(),
                    None,
                    fonte::LIMITE_INTERFACE,
                    pagina.as_deref(),
                )
                .map(|p| (p.videos, p.proxima_pagina)),
                Consulta::Busca(termo) => {
                    // Busca usa API com paginação; fallback yt-dlp só na primeira página.
                    if youtube::configurada() {
                        let usar_filtros = ordem != "relevance" || duracao != "any" || ao_vivo;
                        let r = if usar_filtros {
                            youtube::buscar_avancado_pagina(
                                &youtube::BuscaAvancada {
                                    termo: termo.clone(),
                                    limite: fonte::LIMITE_INTERFACE,
                                    regiao: Some(regiao.clone()),
                                    ordem: Some(ordem.clone()),
                                    duracao: if duracao == "any" {
                                        None
                                    } else {
                                        Some(duracao.clone())
                                    },
                                    evento_ao_vivo: if ao_vivo {
                                        Some("live".to_string())
                                    } else {
                                        None
                                    },
                                    ..Default::default()
                                },
                                pagina.as_deref(),
                            )
                            .map(|p| (p.videos, p.proxima_pagina))
                        } else {
                            youtube::buscar_pagina(
                                &termo,
                                fonte::LIMITE_INTERFACE,
                                pagina.as_deref(),
                            )
                            .map(|p| (p.videos, p.proxima_pagina))
                        };
                        match r {
                            Ok(v) => Ok(v),
                            Err(erro) => {
                                if pagina.is_none() && !usar_filtros {
                                    eprintln!("aviso: API do YouTube indisponível ({erro}); usando yt-dlp");
                                    ytdlp::buscar(&termo, fonte::LIMITE_INTERFACE)
                                        .map(|v| (v, None))
                                } else {
                                    Err(erro)
                                }
                            }
                        }
                    } else {
                        ytdlp::buscar(&termo, fonte::LIMITE_INTERFACE).map(|v| (v, None))
                    }
                }
            };

            // Mostra a lista imediatamente e baixa as miniaturas em segundo
            // plano; antes a espera pelas 50 imagens atrasava a tela toda.
            let miniaturas = resultado.as_ref().ok().map(|(videos, _)| videos.clone());

            sender.input(Mensagem::Resultados {
                geracao,
                videos: resultado,
                anexar,
            });

            if let Some(videos) = miniaturas {
                fonte::preparar_miniaturas(&videos);
                sender.input(Mensagem::MiniaturasProntas { geracao });
            }
        });
    }

    fn exibir_resultados(
        &mut self,
        novos: Vec<VideoResumo>,
        proxima_pagina: Option<String>,
        anexar: bool,
        sender: &ComponentSender<Self>,
    ) {
        if !anexar {
            self.limpar_grade();
            self.videos.clear();
        }

        let inicio = self.videos.len();
        self.proxima_pagina = proxima_pagina;
        self.videos.extend(novos);

        if self.videos.is_empty() {
            self.botao_mais.set_visible(false);
            self.atualizar_estado("Nenhum vídeo encontrado.", false);
            return;
        }

        let novos_itens: Vec<gtk::glib::BoxedAnyObject> = self.videos[inicio..]
            .iter()
            .cloned()
            .map(gtk::glib::BoxedAnyObject::new)
            .collect();
        self.modelo.splice(inicio as u32, 0, &novos_itens);

        let total = self.videos.len();
        let texto = if total == 1 {
            format!("{} · 1 vídeo", self.cabecalho)
        } else {
            format!("{} · {total} vídeos", self.cabecalho)
        };
        self.atualizar_estado(&texto, false);
        self.botao_mais.set_visible(self.proxima_pagina.is_some());

        if self.modo_player {
            self.atualizar_lateral(sender);
        }
        if !anexar {
            let rolagem = self.rolagem.clone();
            gtk::glib::idle_add_local_once(move || {
                rolagem.vadjustment().set_value(0.0);
            });
        }
    }

    fn limpar_grade(&self) {
        self.modelo.remove_all();
    }

    fn atualizar_estado(&self, texto: &str, erro: bool) {
        self.estado.set_text(texto);

        if erro {
            self.estado.add_css_class("erro");
        } else {
            self.estado.remove_css_class("erro");
        }
    }

    fn mostrar_erro(&self, prefixo: &str, erro: &Erro) {
        let mut texto = format!("{prefixo}: {erro}");
        if let Some(dica) = ytdlp::dica_para_erro(erro) {
            texto.push(' ');
            texto.push_str(dica);
        }
        self.atualizar_estado(&texto, true);
        eprintln!("{prefixo}: {erro}");
    }

    /// Mostra um aviso curto sobre a interface sem sobrescrever o estado da lista.
    fn mostrar_toast(&self, texto: &str) {
        let toast = adw::Toast::new(texto);
        toast.set_timeout(3);
        self.toasts.add_toast(toast);
    }

    /// Mostra recentes e agenda o autocomplete remoto com debounce.
    ///
    /// O atraso roda no loop principal (`glib`), sem uma thread dormindo por
    /// tecla; a requisição só nasce quando o usuário para de digitar.
    fn solicitar_sugestoes(&mut self, termo: String, sender: &ComponentSender<Self>) {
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
                sender_sugestoes.input(Mensagem::SugestoesRecebidas {
                    geracao,
                    termo: termo_thread,
                    sugestoes: resultado,
                });
            });
        });
        self.debounce_sugestoes.set(Some(fonte));
    }

    /// Cancela a requisição de autocomplete agendada, se houver.
    fn cancelar_debounce(&self) {
        if let Some(fonte) = self.debounce_sugestoes.take() {
            fonte.remove();
        }
    }

    /// Fecha e esvazia o dropdown de sugestões.
    fn limpar_sugestoes(&mut self) {
        self.cancelar_debounce();
        self.sugestoes_popover.popdown();
        while let Some(filho) = self.sugestoes_lista.first_child() {
            self.sugestoes_lista.remove(&filho);
        }
        self.sugestoes.clear();
        self.sugestoes_textos.borrow_mut().clear();
    }

    /// Redesenha o dropdown de sugestões e o abre se houver itens.
    fn definir_sugestoes(&mut self, itens: Vec<Sugestao>, sender: &ComponentSender<Self>) {
        while let Some(filho) = self.sugestoes_lista.first_child() {
            self.sugestoes_lista.remove(&filho);
        }

        {
            let mut textos = self.sugestoes_textos.borrow_mut();
            textos.clear();
            textos.extend(itens.iter().map(|item| item.texto().to_string()));
        }
        self.sugestoes = itens;

        for item in &self.sugestoes {
            let linha = montar_linha_sugestao(item, sender);
            self.sugestoes_lista.append(&linha);
        }

        if self.sugestoes.is_empty() {
            self.sugestoes_popover.popdown();
            return;
        }

        // Deixa a primeira linha pronta para o Enter.
        if let Some(primeira) = self.sugestoes_lista.row_at_index(0) {
            self.sugestoes_lista.select_row(Some(&primeira));
        }
        self.sugestoes_popover.popup();
    }

    /// Entra no layout de "assistindo": vídeo à esquerda, recomendações à direita.
    fn entrar_modo_player(&mut self, sender: &ComponentSender<Self>) {
        self.modo_player = true;
        self.atualizar_titulo_lateral();
        self.revelador_video.set_vexpand(true);
        self.area_video.set_vexpand(true);
        self.filtros.set_visible(false);
        self.rolagem.set_visible(false);
        self.coluna_direita
            .set_visible(!self.janela.is_fullscreen());
        self.atualizar_lateral(sender);
    }

    /// Volta ao layout de navegação (grade de vídeos).
    fn sair_modo_player(&mut self) {
        self.modo_player = false;
        self.revelador_video.set_vexpand(false);
        self.area_video.set_vexpand(false);
        self.filtros.set_visible(true);
        self.rolagem.set_visible(true);
        self.coluna_direita.set_visible(false);
        self.limpar_lateral();
    }

    /// Recomeça a lista lateral a partir dos vídeos já carregados.
    fn atualizar_lateral(&self, sender: &ComponentSender<Self>) {
        self.limpar_lateral();

        let mut adicionados = 0usize;
        for video in &self.videos {
            if self.video_atual.as_deref() == Some(video.id.as_str()) {
                continue;
            }

            let cartao = montar_cartao_lateral(video, adicionados, sender);
            self.lista_lateral.append(&cartao);
            adicionados += 1;

            if adicionados >= 30 {
                break;
            }
        }

        if adicionados == 0 {
            let vazio = gtk::Label::new(Some("Nenhuma recomendação disponível."));
            vazio.add_css_class("meta");
            vazio.set_margin_all(12);
            vazio.set_wrap(true);
            self.lista_lateral.append(&vazio);
        }
    }

    fn limpar_lateral(&self) {
        while let Some(filho) = self.lista_lateral.first_child() {
            self.lista_lateral.remove(&filho);
        }
    }

    fn atualizar_titulo_lateral(&self) {
        let texto = match &self.consulta {
            Consulta::Busca(_) => "Resultados",
            Consulta::Tendencias => "A seguir",
        };
        self.titulo_lateral.set_text(texto);
    }

    /// Redesenha grade e coluna lateral depois que as miniaturas chegaram.
    ///
    /// Recria os itens do modelo para forçar o `bind` da fábrica; a grade
    /// reconstrói apenas as células visíveis.
    fn redesenhar_cartoes(&mut self, sender: &ComponentSender<Self>) {
        let posicao = self.rolagem.vadjustment().value();
        let itens: Vec<gtk::glib::BoxedAnyObject> = self
            .videos
            .iter()
            .cloned()
            .map(gtk::glib::BoxedAnyObject::new)
            .collect();
        let total = self.modelo.n_items();
        self.modelo.splice(0, total, &itens);

        if self.modo_player {
            self.atualizar_lateral(sender);
        } else {
            let rolagem = self.rolagem.clone();
            gtk::glib::idle_add_local_once(move || {
                rolagem.vadjustment().set_value(posicao);
            });
        }
    }

    fn alternar_tela_cheia(&self) {
        if self.janela.is_fullscreen() {
            self.janela.unfullscreen();
        } else {
            self.janela.fullscreen();
        }
    }

    /// Sincroniza topo, colunas e ícone com o estado de tela cheia da janela.
    fn atualizar_tela_cheia(&self, sender: &ComponentSender<Self>) {
        let cheia = self.janela.is_fullscreen();
        let icone = if cheia {
            "view-restore-symbolic"
        } else {
            "view-fullscreen-symbolic"
        };
        self.barra.icone_tela_cheia.set_icon_name(Some(icone));
        self.topo.set_visible(!cheia);

        if self.modo_player {
            self.filtros.set_visible(false);
            self.rolagem.set_visible(false);
            self.coluna_direita.set_visible(!cheia);
            self.revelador_video.set_vexpand(true);
            self.area_video.set_vexpand(true);
        } else {
            self.filtros.set_visible(true);
            self.rolagem.set_visible(true);
            self.coluna_direita.set_visible(false);
            self.revelador_video.set_vexpand(false);
            self.area_video.set_vexpand(false);
        }

        // Redimensionar a janela X11 filha depois da mudança de layout.
        let sender_ajuste = sender.clone();
        gtk::glib::timeout_add_local_once(Duration::from_millis(180), move || {
            sender_ajuste.input(Mensagem::AjustarVideo);
        });
    }

    /// Prepara a barra para um vídeo recém-escolhido, antes do mpv responder.
    fn preparar_barra(&mut self) {
        self.barra.ajustando.set(false);
        self.barra.escala.set_range(0.0, 1.0);
        self.barra.escala.set_value(0.0);
        self.barra.tempo.set_text("Carregando vídeo…");
        self.barra
            .icone_pausa
            .set_icon_name(Some("media-playback-pause-symbolic"));
        self.barra.revelador.set_reveal_child(true);
    }

    /// Reflete na barra o retrato enviado pelo observador do mpv.
    fn aplicar_estado(&mut self, estado: &player::EstadoPlayer) {
        if let Some(video) = &self.video_embutido {
            if self.revelador_video.reveals_child() {
                video.ajustar(&self.janela, &self.area_video);
                if estado.ocioso {
                    // Sem vídeo o child X11 fica transparente e mostra o
                    // desktop; esconde e deixa o fundo preto do GTK aparecer.
                    video.ocultar();
                } else {
                    video.mostrar();
                }
            }
        }

        let icone = if estado.pausado || estado.ocioso {
            "media-playback-start-symbolic"
        } else {
            "media-playback-pause-symbolic"
        };
        self.barra.icone_pausa.set_icon_name(Some(icone));

        // Enquanto o mpv resolve o vídeo (yt-dlp), ainda não há duração nem
        // posição real: mantém o aviso "Carregando vídeo…" em vez de zerar.
        let carregando = self.barra.revelador.reveals_child()
            && !estado.fim
            && estado.duracao.is_none()
            && estado.posicao.unwrap_or(0.0) <= 0.0;

        if !carregando {
            let duracao = estado.duracao.unwrap_or(0.0);
            if duracao > 0.0 && (self.barra.escala.adjustment().upper() - duracao).abs() > 0.5 {
                self.barra.escala.set_range(0.0, duracao);
            }

            let posicao = estado.posicao.unwrap_or(0.0).max(0.0);

            if !self.barra.ajustando.get() {
                let limite = self.barra.escala.adjustment().upper().max(0.0);
                self.barra.escala.set_value(posicao.min(limite));
            }

            let total = if duracao > 0.0 {
                formato::duracao(Some(duracao as u64))
            } else {
                "--:--".to_string()
            };
            self.barra.tempo.set_text(&format!(
                "{} / {total}",
                formato::duracao(Some(posicao as u64))
            ));
        }

        if let Some(volume) = estado.volume {
            self.volume_atual = volume;
            if volume > 0.5 {
                self.volume_antes_mudo = volume;
            }
            if (self.barra.volume.value() - volume).abs() > 0.5 {
                self.barra.volume.set_value(volume);
            }

            let icone = if volume <= 0.0 {
                "audio-volume-muted-symbolic"
            } else if volume < 50.0 {
                "audio-volume-medium-symbolic"
            } else {
                "audio-volume-high-symbolic"
            };
            self.barra.icone_volume.set_icon_name(Some(icone));
        }

        // Só mantém a barra no modo "assistindo"; depois de parar ou terminar
        // (sem próximo vídeo) ela precisa sumir junto com o player.
        if self.modo_player && (!estado.ocioso || estado.fim) {
            self.barra.revelador.set_reveal_child(true);
        }
    }

    fn salvar_preferencias(&self) {
        let _ = biblioteca::salvar_preferencias(&biblioteca::Preferencias {
            volume: Some(self.volume_atual),
            sponsorblock: Some(self.sponsorblock_ativo),
            regiao: Some(self.regiao.clone()),
            idioma: Some(self.idioma.clone()),
            autoplay: Some(self.autoplay_ativo),
            qualidade: Some(self.qualidade.clone()),
            velocidade: Some(self.velocidade),
            repetir: Some(self.repetir),
        });
    }

    fn executar_controle<F>(&self, sender: &ComponentSender<Self>, acao: F)
    where
        F: FnOnce() -> Result<(), Erro> + Send + 'static,
    {
        let sender = sender.clone();
        thread::spawn(move || {
            let resultado = acao();
            sender.input(Mensagem::Controle(resultado));
        });
    }

    fn verificar_sponsorblock(
        &mut self,
        estado: &player::EstadoPlayer,
        sender: &ComponentSender<Self>,
    ) {
        if !self.sponsorblock_ativo || self.segmentos.is_empty() {
            return;
        }

        let Some(posicao) = estado.posicao else {
            return;
        };

        if estado.pausado || estado.ocioso {
            return;
        }

        let Some((destino, segmento)) = sponsorblock::salto_para(posicao, &self.segmentos) else {
            return;
        };

        if self
            .ultimo_salto
            .is_some_and(|ultimo| (ultimo - destino).abs() < 1.0)
        {
            return;
        }

        self.ultimo_salto = Some(destino);
        let categoria = segmento.categoria.clone();
        self.atualizar_estado(
            &format!("SponsorBlock: pulando trecho ({categoria})…"),
            false,
        );

        self.executar_controle(sender, move || player::ir_para(destino));
    }

    fn preparar_video_embutido(&mut self) -> Option<u64> {
        self.revelador_video.set_reveal_child(true);

        if let Some(video) = &self.video_embutido {
            video.ocultar();
            video.ajustar(&self.janela, &self.area_video);
            return Some(video.id());
        }

        match crate::embutido::JanelaVideo::criar(&self.janela, &self.area_video) {
            Some(video) => {
                let wid = video.id();
                self.video_embutido = Some(video);
                Some(wid)
            }
            None => {
                // Sem embed X11 disponível: cai para janela externa do mpv.
                self.atualizar_estado("Embed indisponível; usando janela externa do mpv.", false);
                self.revelador_video.set_reveal_child(false);
                None
            }
        }
    }
}

/// Buscas recentes que começam com o termo digitado (sem diferenciar caixa).
fn buscas_compativeis(termo: &str) -> Vec<String> {
    let prefixo = termo.trim().to_lowercase();
    if prefixo.is_empty() {
        return biblioteca::carregar_buscas();
    }

    biblioteca::carregar_buscas()
        .into_iter()
        .filter(|busca| busca.to_lowercase().starts_with(&prefixo))
        .collect()
}

/// Abre a janela principal do RustTube.
pub fn executar() -> Result<(), Erro> {
    let programa = std::env::args()
        .next()
        .unwrap_or_else(|| "rusttube".to_string());
    let app = RelmApp::new("br.rusttube.RustTube").with_args(vec![programa]);
    app.run::<JanelaPrincipal>(());
    Ok(())
}

fn normalizar_qualidade(valor: &str) -> &'static str {
    match valor.trim() {
        "360" => "360",
        "480" => "480",
        "720" => "720",
        "1080" => "1080",
        "best" => "best",
        _ => "auto",
    }
}

fn rotulo_qualidade(qualidade: &str) -> &'static str {
    match qualidade {
        "360" => "Qualidade: 360p",
        "480" => "Qualidade: 480p",
        "720" => "Qualidade: 720p",
        "1080" => "Qualidade: 1080p",
        "best" => "Qualidade: melhor disponível",
        _ => "Qualidade: automática (H.264 ≤720p)",
    }
}

fn indice_qualidade(qualidade: &str) -> u32 {
    match qualidade {
        "720" => 1,
        "480" => 2,
        "360" => 3,
        "1080" => 4,
        "best" => 5,
        _ => 0,
    }
}

fn qualidade_do_indice(indice: u32) -> &'static str {
    match indice {
        1 => "720",
        2 => "480",
        3 => "360",
        4 => "1080",
        5 => "best",
        _ => "auto",
    }
}

const VELOCIDADES: [(f64, &str); 6] = [
    (0.5, "0,5x"),
    (0.75, "0,75x"),
    (1.0, "1x"),
    (1.25, "1,25x"),
    (1.5, "1,5x"),
    (2.0, "2x"),
];

fn rotulo_velocidade(velocidade: f64) -> &'static str {
    VELOCIDADES
        .iter()
        .find(|(valor, _)| (velocidade - *valor).abs() < 0.01)
        .map(|(_, rotulo)| *rotulo)
        .unwrap_or("1x")
}

fn indice_velocidade(velocidade: f64) -> u32 {
    VELOCIDADES
        .iter()
        .position(|(valor, _)| (velocidade - *valor).abs() < 0.01)
        .unwrap_or(2) as u32
}

fn velocidade_do_indice(indice: u32) -> f64 {
    VELOCIDADES
        .get(indice as usize)
        .map(|(velocidade, _)| *velocidade)
        .unwrap_or(1.0)
}

fn instalar_estilo() {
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

fn montar(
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
                sender_tecla.input(Mensagem::AlternarPausa);
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::j | gtk::gdk::Key::J | gtk::gdk::Key::Left => {
                sender_tecla.input(Mensagem::Mover(-10.0));
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::l | gtk::gdk::Key::L | gtk::gdk::Key::Right => {
                sender_tecla.input(Mensagem::Mover(10.0));
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::m | gtk::gdk::Key::M => {
                sender_tecla.input(Mensagem::AlternarMudo);
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::F11 => {
                sender_tecla.input(Mensagem::AlternarTelaCheia);
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::Up => {
                sender_tecla.input(Mensagem::AjustarVolume(5.0));
                gtk::glib::Propagation::Stop
            }
            gtk::gdk::Key::Down => {
                sender_tecla.input(Mensagem::AjustarVolume(-5.0));
                gtk::glib::Propagation::Stop
            }
            _ => gtk::glib::Propagation::Proceed,
        }
    });
    janela.add_controller(tecla);

    (widgets, barra)
}

fn montar_topo(
    janela: &gtk::ApplicationWindow,
    sender: &ComponentSender<JanelaPrincipal>,
) -> (gtk::CenterBox, BuscaWidgets) {
    let topo = gtk::CenterBox::new();
    topo.add_css_class("topo");

    let marca = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    marca.set_valign(gtk::Align::Center);

    let bytes = gtk::glib::Bytes::from_static(include_bytes!("../assets/rustacean-play.png"));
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
    caixa_busca.set_size_request(537, 40);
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
    sugestoes_popover.set_has_arrow(false);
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
    sugestoes_popover.set_child(Some(&sugestoes_lista));

    let sugestoes_textos: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    let sender_texto = sender.clone();
    entrada.connect_changed(move |campo| {
        sender_texto.input(Mensagem::TextoBusca(campo.text().to_string()));
    });

    // Ao focar, mostra o histórico (ou as sugestões do texto atual).
    let foco = gtk::EventControllerFocus::new();
    let sender_foco = sender.clone();
    foco.connect_enter(move |_| {
        sender_foco.input(Mensagem::MostrarSugestoes);
    });
    let sender_sem_foco = sender.clone();
    foco.connect_leave(move |_| {
        sender_sem_foco.input(Mensagem::FecharSugestoes);
    });
    entrada.add_controller(foco);

    // Clicar no campo (mesmo já focado) reabre o dropdown.
    let clique_entrada = gtk::GestureClick::new();
    clique_entrada.set_propagation_phase(gtk::PropagationPhase::Capture);
    let sender_clique_entrada = sender.clone();
    clique_entrada.connect_released(move |_, _, _, _| {
        sender_clique_entrada.input(Mensagem::MostrarSugestoes);
    });
    entrada.add_controller(clique_entrada);

    let textos_ativos = sugestoes_textos.clone();
    let sender_ativos = sender.clone();
    sugestoes_lista.connect_row_activated(move |_, linha| {
        let indice = linha.index() as usize;
        if let Some(texto) = textos_ativos.borrow().get(indice).cloned() {
            sender_ativos.input(Mensagem::AceitarSugestao(texto));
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
                        sender_teclado.input(Mensagem::AceitarSugestao(texto));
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
    // fora da caixa de busca.
    let clique_fora = gtk::GestureClick::new();
    clique_fora.set_propagation_phase(gtk::PropagationPhase::Capture);
    let caixa_clique = caixa_busca.clone();
    let janela_clique = janela.clone();
    let sender_clique = sender.clone();
    clique_fora.connect_pressed(move |_, _, x, y| {
        let dentro = caixa_clique
            .compute_bounds(&janela_clique)
            .map(|limites| {
                let ponto = gtk::graphene::Point::new(x as f32, y as f32);
                limites.contains_point(&ponto)
            })
            .unwrap_or(false);
        if !dentro {
            sender_clique.input(Mensagem::FecharSugestoes);
        }
    });
    janela.add_controller(clique_fora);

    let avatar = gtk::MenuButton::new();
    avatar.add_css_class("avatar-botao");
    let letra = gtk::Label::new(Some("G"));
    letra.add_css_class("avatar");
    letra.set_size_request(32, 32);
    letra.set_halign(gtk::Align::Center);
    letra.set_valign(gtk::Align::Center);
    avatar.set_child(Some(&letra));
    avatar.set_tooltip_text(Some("Menu"));

    let menu = gtk::Popover::new();
    let menu_caixa = gtk::Box::new(gtk::Orientation::Vertical, 4);
    menu_caixa.set_margin_all(8);

    let atualizar = gtk::Button::with_label("Atualizar tendências");
    atualizar.add_css_class("flat");
    let sender_atualizar = sender.clone();
    atualizar.connect_clicked(move |_| sender_atualizar.input(Mensagem::CarregarTendencias));

    let historico = gtk::Button::with_label("Histórico");
    historico.add_css_class("flat");
    let sender_h = sender.clone();
    historico.connect_clicked(move |_| sender_h.input(Mensagem::MostrarHistorico));

    let inscricoes = gtk::Button::with_label("Inscrições (RSS)");
    inscricoes.add_css_class("flat");
    let sender_i = sender.clone();
    inscricoes.connect_clicked(move |_| sender_i.input(Mensagem::MostrarInscricoes));

    let gerenciar = gtk::Button::with_label("Gerenciar inscrições");
    gerenciar.add_css_class("flat");
    let sender_g = sender.clone();
    gerenciar.connect_clicked(move |_| sender_g.input(Mensagem::GerenciarInscricoes));

    let atualizar_app = gtk::Button::with_label("Buscar atualização");
    atualizar_app.add_css_class("flat");
    let sender_u = sender.clone();
    atualizar_app.connect_clicked(move |_| sender_u.input(Mensagem::BuscarAtualizacao));

    let atalhos = gtk::Button::with_label("Atalhos do teclado");
    atalhos.add_css_class("flat");
    let janela_atalhos = janela.clone();
    atalhos.connect_clicked(move |_| mostrar_atalhos(&janela_atalhos));

    let sobre = gtk::Button::with_label("Sobre o RustTube");
    sobre.add_css_class("flat");
    let janela_sobre = janela.clone();
    sobre.connect_clicked(move |_| mostrar_sobre(&janela_sobre));

    let abrir_config = gtk::Button::with_label("Abrir configuração");
    abrir_config.add_css_class("flat");
    abrir_config.connect_clicked(move |_| {
        let caminho = crate::configuracao::caminho_configuracao();
        if let Some(pai) = caminho.parent() {
            let _ = std::fs::create_dir_all(pai);
            let _ = std::process::Command::new("xdg-open").arg(pai).spawn();
        }
    });

    let voltar_lista = gtk::Button::with_label("Voltar à posição da lista");
    voltar_lista.add_css_class("flat");
    let sender_vl = sender.clone();
    voltar_lista.connect_clicked(move |_| sender_vl.input(Mensagem::VoltarLista));

    let dica = gtk::Label::new(Some(
        "Atalhos: Espaço/K pausa · J/L seek · M mudo · ↑/↓ volume · F11 tela cheia. Busca: regiao:BR ou idioma:pt_BR",
    ));
    dica.add_css_class("meta");
    dica.set_xalign(0.0);
    dica.set_wrap(true);
    dica.set_max_width_chars(28);

    let sair = gtk::Button::with_label("Sair");
    sair.add_css_class("flat");
    let janela_sair = janela.clone();
    sair.connect_clicked(move |_| janela_sair.close());

    menu_caixa.append(&atualizar);
    menu_caixa.append(&historico);
    menu_caixa.append(&inscricoes);
    menu_caixa.append(&gerenciar);
    menu_caixa.append(&atualizar_app);
    menu_caixa.append(&abrir_config);

    let conta_entrar = gtk::Button::with_label("Conectar conta Google");
    conta_entrar.add_css_class("flat");
    let sender_ce = sender.clone();
    conta_entrar.connect_clicked(move |_| sender_ce.input(Mensagem::ContaEntrar));

    let conta_status = gtk::Button::with_label("Status da conta");
    conta_status.add_css_class("flat");
    let sender_cs = sender.clone();
    conta_status.connect_clicked(move |_| sender_cs.input(Mensagem::ContaStatus));

    let conta_sair = gtk::Button::with_label("Desconectar conta");
    conta_sair.add_css_class("flat");
    let sender_cx = sender.clone();
    conta_sair.connect_clicked(move |_| sender_cx.input(Mensagem::ContaSair));

    menu_caixa.append(&conta_entrar);
    menu_caixa.append(&conta_status);
    menu_caixa.append(&conta_sair);

    menu_caixa.append(&voltar_lista);
    menu_caixa.append(&atalhos);
    menu_caixa.append(&sobre);
    menu_caixa.append(&dica);
    menu_caixa.append(&sair);
    menu.set_child(Some(&menu_caixa));
    avatar.set_popover(Some(&menu));

    let fim = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    fim.set_valign(gtk::Align::Center);
    fim.append(&avatar);
    topo.set_end_widget(Some(&fim));

    let sender_acao = sender.clone();
    let entrada_acao = entrada.clone();
    acao.connect_clicked(move |_| {
        sender_acao.input(Mensagem::Buscar(entrada_acao.text().to_string()));
    });

    let sender_enter = sender.clone();
    entrada.connect_activate(move |campo| {
        sender_enter.input(Mensagem::Buscar(campo.text().to_string()));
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

fn montar_corpo(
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

    // Grade virtualizada: só as células visíveis viram widgets, as colunas se
    // adaptam à largura da janela e o bind é refeito quando as miniaturas
    // terminam de baixar.
    let modelo = gio::ListStore::new::<gtk::glib::BoxedAnyObject>();
    let grade = gtk::GridView::builder()
        .min_columns(2)
        .max_columns(5)
        .single_click_activate(true)
        .build();
    grade.add_css_class("grade-videos");
    grade.set_hexpand(true);
    grade.set_vexpand(true);
    // A altura das linhas vem do tamanho natural das células, não do mínimo,
    // para a miniatura 16:9 (altura-para-largura) não colapsar.
    grade.set_vscroll_policy(gtk::ScrollablePolicy::Natural);

    let selecao = gtk::SingleSelection::new(Some(modelo.clone()));
    selecao.set_autoselect(false);
    selecao.set_can_unselect(true);
    grade.set_model(Some(&selecao));

    let fabrica = gtk::SignalListItemFactory::new();
    fabrica.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        item.set_activatable(true);
        item.set_focusable(false);
    });

    let sender_bind = sender.clone();
    fabrica.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        let Some(objeto) = item.item().and_downcast::<gtk::glib::BoxedAnyObject>() else {
            return;
        };
        let Ok(video) = objeto.try_borrow::<VideoResumo>() else {
            return;
        };
        let cartao = montar_cartao(&video, item.position() as usize, &sender_bind);
        item.set_child(Some(&cartao));
    });
    grade.set_factory(Some(&fabrica));

    let selecao_ativar = selecao.clone();
    let sender_ativar = sender.clone();
    grade.connect_activate(move |_, posicao| {
        let Some(objeto) = selecao_ativar.item(posicao) else {
            return;
        };
        let Ok(objeto) = objeto.downcast::<gtk::glib::BoxedAnyObject>() else {
            return;
        };
        let Ok(video) = objeto.try_borrow::<VideoResumo>() else {
            return;
        };
        sender_ativar.input(Mensagem::AbrirVideo {
            url: video.url.clone(),
            titulo: video.titulo.clone(),
            canal: video.canal.clone(),
        });
    });

    let rolagem = gtk::ScrolledWindow::new();
    rolagem.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    rolagem.set_hexpand(true);
    rolagem.set_vexpand(true);
    rolagem.set_child(Some(&grade));
    conteudo.append(&rolagem);

    let botao_mais = gtk::Button::with_label("Carregar mais");
    botao_mais.add_css_class("botao-mais");
    botao_mais.set_halign(gtk::Align::Center);
    botao_mais.set_margin_top(12);
    botao_mais.set_margin_bottom(8);
    botao_mais.set_visible(false);
    let sender_mais = sender.clone();
    botao_mais.connect_clicked(move |_| sender_mais.input(Mensagem::CarregarMais));
    conteudo.append(&botao_mais);

    let sender_scroll = sender.clone();
    rolagem.vadjustment().connect_value_changed(move |adj| {
        let restante = adj.upper() - (adj.value() + adj.page_size());
        if restante < 400.0 {
            sender_scroll.input(Mensagem::CarregarMais);
        }
    });

    let toasts = adw::ToastOverlay::new();

    // Coluna de recomendações do modo "assistindo" (oculta fora dele).
    let (coluna_direita, titulo_lateral, lista_lateral) = montar_coluna_direita(sender);
    coluna_direita.set_visible(false);

    principal.append(&conteudo);
    corpo.append(&principal);
    corpo.append(&coluna_direita);

    (
        corpo,
        Widgets {
            topo: topo.clone(),
            modelo,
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

fn montar_filtros(sender: &ComponentSender<JanelaPrincipal>) -> gtk::Box {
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
        s.input(Mensagem::DefinirFiltroOrdem(v.to_string()));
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
        s.input(Mensagem::DefinirFiltroDuracao(v.to_string()));
    });
    caixa.append(&duracao);

    let ao_vivo = gtk::CheckButton::with_label("Ao vivo");
    let s = sender.clone();
    ao_vivo.connect_toggled(move |c| {
        s.input(Mensagem::DefinirFiltroAoVivo(c.is_active()));
    });
    caixa.append(&ao_vivo);

    caixa
}

fn montar_coluna_direita(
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

fn montar_cartao_lateral(
    video: &VideoResumo,
    indice: usize,
    sender: &ComponentSender<JanelaPrincipal>,
) -> gtk::Button {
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

    caixa.append(&miniatura);
    caixa.append(&textos);
    botao.set_child(Some(&caixa));

    let _ = indice;

    let sender_clique = sender.clone();
    let url = video.url.clone();
    let titulo_clique = video.titulo.clone();
    let canal_clique = video.canal.clone();
    botao.connect_clicked(move |_| {
        sender_clique.input(Mensagem::AbrirVideo {
            url: url.clone(),
            titulo: titulo_clique.clone(),
            canal: canal_clique.clone(),
        });
    });

    botao
}

fn montar_area_video() -> (gtk::Revealer, gtk::DrawingArea) {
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

fn montar_barra(sender: &ComponentSender<JanelaPrincipal>) -> BarraPlayer {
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
                sender.input(Mensagem::IrPara(valor));
            }
        });

        gtk::glib::Propagation::Proceed
    });

    barra.append(&escala);

    let linha = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    linha.add_css_class("barra-linha");
    linha.set_valign(gtk::Align::Center);
    barra.append(&linha);

    let pausa = botao_icone("media-playback-pause-symbolic", 24);
    pausa.add_css_class("barra-pausa");
    pausa.set_tooltip_text(Some("Pausar ou continuar"));
    let sender_pausa = sender.clone();
    pausa.connect_clicked(move |_| sender_pausa.input(Mensagem::AlternarPausa));
    let icone_pausa = pausa
        .child()
        .and_downcast::<gtk::Image>()
        .expect("o botão de pausa contém uma imagem");
    linha.append(&pausa);

    // Volume em popover para manter a barra enxuta.
    let icone_volume = gtk::Image::from_icon_name("audio-volume-high-symbolic");
    icone_volume.set_pixel_size(20);
    let volume_botao = gtk::MenuButton::new();
    volume_botao.add_css_class("icone");
    volume_botao.set_cursor_from_name(Some("pointer"));
    volume_botao.set_tooltip_text(Some("Volume"));
    volume_botao.set_child(Some(&icone_volume));

    let volume = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    volume.add_css_class("volume");
    volume.set_draw_value(false);
    volume.set_size_request(140, -1);
    volume.set_valign(gtk::Align::Center);
    volume.set_value(100.0);

    let sender_volume = sender.clone();
    volume.connect_change_value(move |_, _, valor| {
        sender_volume.input(Mensagem::Volume(valor));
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
        sender_autoplay.input(Mensagem::AlternarAutoplay(botao.is_active()));
    });
    linha.append(&autoplay);

    let engrenagem = gtk::MenuButton::new();
    engrenagem.add_css_class("icone");
    engrenagem.set_cursor_from_name(Some("pointer"));
    engrenagem.set_tooltip_text(Some("Opções do player"));
    let icone_engrenagem = gtk::Image::from_icon_name("emblem-system-symbolic");
    icone_engrenagem.set_pixel_size(18);
    engrenagem.set_child(Some(&icone_engrenagem));

    let menu_player = gtk::Popover::new();
    let menu_player_caixa = gtk::Box::new(gtk::Orientation::Vertical, 6);
    menu_player_caixa.set_margin_all(10);

    let rotulo_qualidade_menu = gtk::Label::new(Some("Qualidade do vídeo"));
    rotulo_qualidade_menu.add_css_class("meta");
    rotulo_qualidade_menu.set_xalign(0.0);
    menu_player_caixa.append(&rotulo_qualidade_menu);

    let qualidade_menu = gtk::DropDown::from_strings(&[
        "Automática (H.264 ≤720p)",
        "720p",
        "480p",
        "360p",
        "1080p",
        "Melhor disponível",
    ]);
    qualidade_menu.set_selected(indice_qualidade(&player::qualidade_atual()));
    let sender_qualidade_menu = sender.clone();
    qualidade_menu.connect_selected_notify(move |menu| {
        sender_qualidade_menu.input(Mensagem::DefinirQualidade(
            qualidade_do_indice(menu.selected()).to_string(),
        ));
    });
    menu_player_caixa.append(&qualidade_menu);

    let rotulo_velocidade_menu = gtk::Label::new(Some("Velocidade"));
    rotulo_velocidade_menu.add_css_class("meta");
    rotulo_velocidade_menu.set_xalign(0.0);
    menu_player_caixa.append(&rotulo_velocidade_menu);

    let velocidade_menu =
        gtk::DropDown::from_strings(&["0,5x", "0,75x", "1x", "1,25x", "1,5x", "2x"]);
    velocidade_menu.set_selected(indice_velocidade(player::velocidade_atual()));
    let sender_velocidade_menu = sender.clone();
    velocidade_menu.connect_selected_notify(move |menu| {
        sender_velocidade_menu.input(Mensagem::DefinirVelocidade(velocidade_do_indice(
            menu.selected(),
        )));
    });
    menu_player_caixa.append(&velocidade_menu);

    let repetir = gtk::CheckButton::with_label("Repetir vídeo");
    repetir.set_active(player::repetir_atual());
    let sender_repetir = sender.clone();
    repetir.connect_toggled(move |botao| {
        sender_repetir.input(Mensagem::AlternarRepeticao(botao.is_active()));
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
        sender_sponsor.input(Mensagem::AlternarSponsorBlock);
    });
    menu_player_caixa.append(&sponsor);

    let canal_atual = gtk::Button::with_label("Abrir canal do vídeo");
    canal_atual.add_css_class("flat");
    let sender_canal = sender.clone();
    canal_atual.connect_clicked(move |_| sender_canal.input(Mensagem::AbrirCanalAtual));
    menu_player_caixa.append(&canal_atual);

    let fila_btn = gtk::Button::with_label("Tocar próximo da fila");
    fila_btn.add_css_class("flat");
    let sender_f = sender.clone();
    fila_btn.connect_clicked(move |_| sender_f.input(Mensagem::TocarFila));
    menu_player_caixa.append(&fila_btn);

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
    parar.connect_clicked(move |_| sender_parar.input(Mensagem::Parar));
    menu_player_caixa.append(&parar);

    menu_player.set_child(Some(&menu_player_caixa));
    engrenagem.set_popover(Some(&menu_player));
    linha.append(&engrenagem);

    let tela_cheia = botao_icone("view-fullscreen-symbolic", 18);
    tela_cheia.set_tooltip_text(Some("Tela cheia do vídeo"));
    let sender_tela_cheia = sender.clone();
    tela_cheia.connect_clicked(move |_| sender_tela_cheia.input(Mensagem::AlternarTelaCheia));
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
        icone_tela_cheia,
        ajustando,
    }
}

fn extrair_parametro_url(texto: &str, nome: &str) -> Option<String> {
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

fn montar_cartao(
    video: &VideoResumo,
    indice: usize,
    sender: &ComponentSender<JanelaPrincipal>,
) -> gtk::Box {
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
        foto.set_halign(gtk::Align::Fill);
        foto.set_valign(gtk::Align::Fill);
        miniatura.attach(&foto, 0, 0, 1, 1);
    } else {
        let fundo = gtk::Box::new(gtk::Orientation::Vertical, 0);
        fundo.set_halign(gtk::Align::Center);
        fundo.set_valign(gtk::Align::Center);
        let texto = gtk::Label::new(Some("RustTube"));
        texto.add_css_class("logo-nome");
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
            sender_canal.input(Mensagem::AbrirCanal(canal_id.clone()));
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

    info.append(&avatar);
    info.append(&textos);

    cartao.append(&info);

    cartao
}

fn etiqueta_miniatura(texto: &str) -> gtk::Label {
    let etiqueta = gtk::Label::new(Some(texto));
    etiqueta.add_css_class("duracao");
    etiqueta.set_halign(gtk::Align::End);
    etiqueta.set_valign(gtk::Align::End);
    etiqueta.set_margin_end(8);
    etiqueta.set_margin_bottom(8);
    etiqueta
}

fn inicial(canal: &str) -> String {
    canal
        .trim()
        .chars()
        .next()
        .map(|caractere| caractere.to_uppercase().collect())
        .unwrap_or_else(|| "?".to_string())
}

fn classe_avatar(indice: usize) -> &'static str {
    const CLASSES: [&str; 6] = [
        "avatar-1", "avatar-2", "avatar-3", "avatar-4", "avatar-5", "avatar-6",
    ];

    CLASSES[indice % CLASSES.len()]
}

fn botao_icone(icone: &str, tamanho: i32) -> gtk::Button {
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
fn montar_linha_sugestao(
    item: &Sugestao,
    sender: &ComponentSender<JanelaPrincipal>,
) -> gtk::ListBoxRow {
    let (texto, icone) = match item {
        Sugestao::Recente(texto) => (texto, "document-open-recent-symbolic"),
        Sugestao::Remota(texto) => (texto, "system-search-symbolic"),
    };

    let linha = gtk::ListBoxRow::new();
    linha.set_activatable(true);
    linha.set_can_focus(false);
    linha.set_focus_on_click(false);

    let caixa = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    caixa.add_css_class("sugestoes-linha");

    let imagem = gtk::Image::from_icon_name(icone);
    imagem.set_pixel_size(16);
    imagem.set_valign(gtk::Align::Center);
    caixa.append(&imagem);

    let rotulo = gtk::Label::new(Some(texto));
    rotulo.add_css_class("sugestoes-texto");
    rotulo.set_xalign(0.0);
    rotulo.set_hexpand(true);
    rotulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
    caixa.append(&rotulo);

    if matches!(item, Sugestao::Recente(_)) {
        let remover = gtk::Button::new();
        remover.add_css_class("sugestoes-remover");
        remover.set_tooltip_text(Some("Remover do histórico de buscas"));
        remover.set_focus_on_click(false);

        let icone_remover = gtk::Image::from_icon_name("window-close-symbolic");
        icone_remover.set_pixel_size(14);
        remover.set_child(Some(&icone_remover));

        let termo = texto.clone();
        let sender_remover = sender.clone();
        remover.connect_clicked(move |_| {
            sender_remover.input(Mensagem::RemoverBuscaRecente(termo.clone()));
        });
        caixa.append(&remover);
    }

    linha.set_child(Some(&caixa));
    linha
}

/// Adiciona um atalho à janela nativa de atalhos do GTK.
fn adicionar_atalho(grupo: &gtk::ShortcutsGroup, titulo: &str, acelerador: &str) {
    let atalho = gtk::ShortcutsShortcut::builder()
        .title(titulo)
        .accelerator(acelerador)
        .build();
    grupo.append(&atalho);
}

/// Mostra a janela nativa de atalhos do GTK4.
fn mostrar_atalhos(janela: &gtk::ApplicationWindow) {
    let janela_atalhos = gtk::ShortcutsWindow::builder()
        .transient_for(janela)
        .modal(true)
        .title("Atalhos do RustTube")
        .build();

    let reproducao = gtk::ShortcutsSection::builder().title("Reprodução").build();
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
fn mostrar_sobre(janela: &gtk::ApplicationWindow) {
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

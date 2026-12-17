// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use crate::erro::Erro;
use crate::player::EventoPlayer;
use crate::video::VideoResumo;
use crate::{biblioteca, fonte, formato, player, sponsorblock, sugestoes, youtube, ytdlp};
use relm4::adw;
use relm4::gtk;
use relm4::gtk::gio::prelude::*;
use relm4::gtk::prelude::*;
use relm4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread;
use std::time::Duration;

/// Número de colunas da grade de vídeos (layout estável).
const COLUNAS_PADRAO: usize = 3;

fn colunas_para_largura(largura: i32) -> usize {
    match largura {
        0..=699 => 1,
        700..=1099 => 2,
        1100..=1599 => 3,
        _ => 4,
    }
}

#[derive(Clone, Debug)]
enum Consulta {
    Tendencias,
    Busca(String),
    /// Busca de canais por termo.
    BuscaCanais(String),
    /// Busca de playlists por termo.
    BuscaPlaylists(String),
    /// Uploads de um canal (playlist de uploads).
    CanalUploads(String),
    /// Vídeos mais populares de um canal (busca por visualizações).
    CanalPopulares(String),
    /// Playlist aberta diretamente.
    Playlist(String),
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
    /// Grade manual de cartões (fallback estável; sem GridView).
    grade: gtk::Grid,
    rolagem: gtk::ScrolledWindow,
    estado: gtk::Label,
    filtros: gtk::Box,
    /// Visível apenas no histórico: busca local e botão de limpar tudo.
    historico_barra: gtk::Box,
    historico_busca: gtk::Entry,
    categorias_dropdown: gtk::DropDown,
    cabecalho_canal: gtk::Box,
    canal_avatar: gtk::Label,
    canal_avatar_imagem: gtk::Picture,
    canal_titulo: gtk::Label,
    canal_detalhe: gtk::Label,
    canal_descricao: gtk::Label,
    botao_inscrever_canal: gtk::Button,
    coluna_direita: gtk::Box,
    titulo_lateral: gtk::Label,
    lista_lateral: gtk::Box,
    /// Layout de "assistindo": player à esquerda e lista à direita.
    modo_player: bool,
    barra: BarraPlayer,
    /// ID do vídeo atual, usado pelo SponsorBlock.
    video_atual: Option<String>,
    /// ID do item de histórico correspondente ao vídeo atual.
    video_hist_id: Option<String>,
    /// Dados completos do vídeo atual (usados ao enfileirar a partir do player).
    video_atual_resumo: Option<VideoResumo>,
    /// Última posição conhecida do vídeo atual: (segundos, duração).
    posicao_atual: Option<(u64, Option<u64>)>,
    /// Instante do último salvamento da posição no histórico.
    ultima_gravacao_posicao: std::time::Instant,
    /// Tentativas automáticas de reprodução já feitas para o vídeo atual.
    tentativas_reproducao: u8,
    /// URL completa do vídeo atual (usada para baixar legendas).
    url_atual: Option<String>,
    /// Legendas/CC ativadas pelo usuário no player.
    legendas_ativo: bool,
    /// Idioma/faixa de legenda escolhido (`None` = automático).
    legenda_idioma: Option<String>,
    /// Descarta resultados antigos de download de legendas.
    geracao_legendas: u64,
    /// Descarta listagens antigas de faixas de legenda.
    geracao_lista_legendas: u64,
    /// Canal do vídeo atual.
    canal_atual: Option<String>,
    /// Playlist de uploads do canal atual (para paginação/abas).
    canal_atual_uploads: Option<String>,
    /// Quando verdadeiro, a grade mostra playlists do canal (não vídeos).
    modo_playlists_canal: bool,
    /// Quando verdadeiro, a grade mostra a lista de canais inscritos.
    ///
    /// A tela de inscrições anexa linhas diretamente à grade, fora de
    /// `cartoes`; o reflow de colunas não deve apagá-las.
    modo_inscricoes: bool,
    /// Observador do mpv (encerrado ao descartar o modelo).
    observador_player: Option<player::ObservadorPlayer>,
    /// Quando verdadeiro, a grade mostra a fila manual ("Assistir depois").
    modo_fila: bool,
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
    /// Verdadeiro quando o vídeo foi recolhido para dar lugar aos comentários.
    video_recolhido: Cell<bool>,
    /// Último estado conhecido do mpv: ocioso (sem vídeo) ou não.
    video_ocioso: Cell<bool>,
    /// Painel "assistindo" (detalhes + comentários) mostrado no modo player.
    painel_assistindo: gtk::ScrolledWindow,
    detalhe_titulo: gtk::Label,
    detalhe_meta: gtk::Label,
    detalhe_curtidas: gtk::Label,
    detalhe_descricao: gtk::Label,
    capitulos_box: gtk::Box,
    capitulos: Vec<(f64, String)>,
    capitulo_ativo_indice: Option<usize>,
    comentarios_status: gtk::Label,
    comentarios_box: gtk::Box,
    botao_mais_comentarios: gtk::Button,
    descricao_completa: String,
    descricao_expandida: bool,
    botao_toggle_descricao: gtk::Button,
    comentarios_proxima_pagina: Option<String>,
    /// Ordem dos comentários: `relevance` ou `time`.
    comentarios_ordem: String,
    /// Caixas onde as respostas de cada comentário são exibidas.
    caixas_respostas: std::collections::HashMap<String, (gtk::Box, gtk::Button)>,
    /// Próxima página de respostas por comentário.
    proximas_paginas_respostas: std::collections::HashMap<String, String>,
    /// Volume atual conhecido (0-130).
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
    /// Grades de miniatura dos cartões, na mesma ordem de `videos`, para
    /// receber as fotos no lugar sem remontar a grade.
    miniaturas: Vec<gtk::Grid>,
    /// Cartões da grade, reaproveitados no reflow responsivo.
    cartoes: Vec<gtk::Box>,
    /// Número atual de colunas da grade.
    colunas: usize,
    /// Última altura 16:9 aplicada às molduras das miniaturas (evita O(n) por lote).
    altura_miniatura: i32,
    /// Índices que já receberam foto; evita `is_file()` repetido a cada lote.
    fotos_aplicadas: Rc<RefCell<Vec<bool>>>,
    /// Geração da aplicação progressiva de miniaturas; increménto cancela a anterior.
    geracao_miniaturas: Rc<Cell<u64>>,
    /// Geração da paginação em voo (libera o guard mesmo se a consulta mudar).
    carregando_mais_geracao: u64,
    /// Barra lateral de navegação.
    barra_lateral: gtk::Box,
    /// Rótulos da barra lateral (ocultados no modo recolhido).
    rotulos_laterais: Vec<gtk::Label>,
    nav_inicio: gtk::Button,
    nav_inscricoes: gtk::Button,
    nav_fila: gtk::Button,
    nav_historico: gtk::Button,
    /// Estado recolhido da barra lateral.
    barra_lateral_recolhida: bool,
    /// Botão "Carregar mais".
    botao_mais: gtk::Button,
    /// Evita disparar várias cargas por rolagem.
    carregando_mais: bool,
    ordem_busca: String,
    duracao_busca: String,
    ao_vivo_busca: bool,
    /// `any` ou `high` (vídeos em HD).
    definicao_busca: String,
    /// Restringe a vídeos com legenda.
    legenda_busca: bool,
    /// Restringe a vídeos incorporáveis.
    incorporavel_busca: bool,
    /// `video`, `channel` ou `playlist`.
    tipo_busca: String,
    /// `any`, `hour`, `day`, `week` ou `month`.
    periodo_busca: String,
    categoria: Option<String>,
    categorias_ids: Vec<String>,
    /// Fila automática com os vídeos seguintes da lista atual.
    fila: Vec<VideoResumo>,
    /// Fila manual persistida ("Assistir depois").
    fila_manual: Vec<VideoResumo>,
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
    /// Intervalo dos botões/atalhos de pulo (segundos).
    pulo_segundos: u32,
    /// Protege contra duplo disparo do pulo (clique + evento duplicado).
    ultimo_pulo_em: std::time::Instant,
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
    grade: gtk::Grid,
    rolagem: gtk::ScrolledWindow,
    estado: gtk::Label,
    filtros: gtk::Box,
    /// Visível apenas no histórico: busca local e botão de limpar tudo.
    historico_barra: gtk::Box,
    historico_busca: gtk::Entry,
    categorias_dropdown: gtk::DropDown,
    cabecalho_canal: gtk::Box,
    canal_avatar: gtk::Label,
    canal_avatar_imagem: gtk::Picture,
    canal_titulo: gtk::Label,
    canal_detalhe: gtk::Label,
    canal_descricao: gtk::Label,
    botao_inscrever_canal: gtk::Button,
    area_video: gtk::DrawingArea,
    revelador_video: gtk::Revealer,
    painel_assistindo: gtk::ScrolledWindow,
    detalhe_titulo: gtk::Label,
    detalhe_meta: gtk::Label,
    detalhe_curtidas: gtk::Label,
    detalhe_descricao: gtk::Label,
    capitulos_box: gtk::Box,
    comentarios_status: gtk::Label,
    comentarios_box: gtk::Box,
    botao_mais_comentarios: gtk::Button,
    botao_toggle_descricao: gtk::Button,
    botao_mais: gtk::Button,
    coluna_direita: gtk::Box,
    titulo_lateral: gtk::Label,
    lista_lateral: gtk::Box,
    barra_lateral: gtk::Box,
    rotulos_laterais: Vec<gtk::Label>,
    nav_inicio: gtk::Button,
    nav_inscricoes: gtk::Button,
    nav_fila: gtk::Button,
    nav_historico: gtk::Button,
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
    /// Liga/desliga as legendas no menu do player.
    check_legendas: gtk::CheckButton,
    /// Mostra/oculta o vídeo quando o usuário está lendo os comentários.
    botao_video: gtk::Button,
    icone_video: gtk::Image,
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
    /// Carrega as tendências do Brasil.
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
    /// Recalcula colunas quando a largura da grade muda.
    ReflowGrade,
    /// Alterna a barra lateral entre expandida e recolhida.
    AlternarBarraLateral,
    AbrirVideo {
        url: String,
        titulo: String,
        canal: Option<String>,
    },
    /// Abre o vídeo no player, opcionalmente a partir de uma posição em segundos.
    IniciarVideo {
        url: String,
        titulo: String,
        canal: Option<String>,
        inicio: Option<f64>,
        /// Tentativa atual de reprodução (0 = primeira; usado no retry automático).
        tentativa: u8,
    },
    /// Volta o vídeo atual ao início e descarta a posição salva.
    RecomecarVideo,
    Reproducao {
        titulo: String,
        resultado: Result<(), Erro>,
    },
    AlternarPausa,
    AlternarMudo,
    AlternarAutoplay(bool),
    /// Liga/desliga as legendas no vídeo atual.
    AlternarLegendas(bool),
    /// Abre o diálogo com as faixas de legenda disponíveis.
    AbrirDialogoLegendas,
    /// Resposta assíncrona da listagem de faixas de legenda.
    LegendasDisponiveis {
        geracao: u64,
        legendas: Result<Vec<ytdlp::LegendaIdioma>, Erro>,
    },
    /// Define o idioma da legenda (`None` = automático).
    DefinirIdiomaLegenda(Option<String>),
    /// Legendas baixadas pelo yt-dlp, prontas para aplicar no mpv.
    LegendasCarregadas {
        geracao: u64,
        resultado: Result<ytdlp::ResultadoLegendas, Erro>,
    },
    /// Resultado da aplicação das legendas no mpv.
    LegendasAplicadas {
        geracao: u64,
        rotulo: String,
        resultado: Result<(), Erro>,
    },
    /// Rolagem do painel de comentários (valor do ajuste vertical).
    RolagemComentarios(f64),
    /// Mostra ou oculta o vídeo para dar lugar aos comentários.
    AlternarVideo,
    /// Reexibe a janela X11 do vídeo após a animação de abertura.
    MostrarVideo,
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
    /// Abre a seção da fila manual ("Assistir depois").
    MostrarFila,
    /// Enfileira um vídeo em "Assistir depois".
    AdicionarFila(Box<VideoResumo>),
    /// Enfileira o vídeo atual a partir do menu do player.
    EnfileirarAtual,
    RemoverFila(String),
    MoverFila {
        id: String,
        para_cima: bool,
    },
    LimparFila,
    MostrarHistorico,
    /// Filtra os cartões do histórico por título/canal, sem reconstruir a grade.
    FiltrarHistorico(String),
    /// Remove um vídeo do histórico e recarrega a lista.
    RemoverDoHistorico(String),
    /// Apaga todo o histórico.
    LimparHistorico,
    MostrarInscricoes,
    /// Feed agregado dos vídeos recentes de todos os canais inscritos.
    MostrarVideosInscricoes,
    MostrarFeedInscricao {
        nome: String,
        feed: String,
        canal_id: String,
    },
    GerenciarInscricoes,
    /// Inscrições foram adicionadas ou removidas no diálogo de gerenciamento.
    InscricoesAlteradas,
    DefinirFiltroOrdem(String),
    DefinirFiltroDuracao(String),
    DefinirFiltroAoVivo(bool),
    DefinirFiltroDefinicao(String),
    DefinirFiltroLegenda(bool),
    DefinirFiltroIncorporavel(bool),
    DefinirFiltroTipo(String),
    DefinirFiltroPeriodo(String),
    DefinirCategoriaIndice(u32),
    /// Aviso não bloqueante vindo de uma thread (por exemplo, cota da API).
    Aviso(String),
    CategoriasCarregadas(Vec<youtube::CategoriaVideo>),
    TocarFila,
    AbrirCanal(String),
    AbrirPlaylist(String),
    AbrirConfiguracoes,
    DefinirRegiaoIdioma {
        regiao: String,
        idioma: String,
    },
    MostrarUploadsCanal,
    MostrarPopularesCanal,
    MostrarPlaylistsCanal,
    MostrarSecoesCanal,
    SecoesCanalCarregadas {
        geracao: u64,
        secoes: Result<Vec<youtube::SecaoCanal>, String>,
    },
    InscreverCanalAtual,
    ResultadosCanais {
        geracao: u64,
        canais: Vec<youtube::CanalResumo>,
        proxima_pagina: Option<String>,
        anexar: bool,
    },
    ResultadosPlaylistsBusca {
        geracao: u64,
        playlists: Vec<youtube::PlaylistResumo>,
        proxima_pagina: Option<String>,
        anexar: bool,
    },
    PlaylistsCanalCarregadas {
        geracao: u64,
        canal_id: String,
        playlists: Result<(Vec<youtube::PlaylistResumo>, Option<String>), String>,
        anexar: bool,
    },
    CabecalhoCanal(youtube::CanalResumo),
    AvatarCanalCarregado {
        canal_id: String,
        caminho: std::path::PathBuf,
    },
    CanalUploadsProntos {
        geracao: u64,
        canal_id: String,
        uploads_playlist: String,
        videos: Vec<VideoResumo>,
        proxima_pagina: Option<String>,
    },
    TituloCabecalho {
        geracao: u64,
        texto: String,
    },
    DefinirQualidade(String),
    DefinirVelocidade(f64),
    AlternarRepeticao(bool),
    BuscarRelativo(f64),
    PularAtras,
    PularFrente,
    DefinirPuloSegundos(u32),
    DetalhesVideoCarregados {
        id: String,
        video: Box<Option<VideoResumo>>,
    },
    ComentariosCarregados {
        id: String,
        comentarios: Result<youtube::PaginaComentarios, String>,
        anexar: bool,
    },
    CarregarMaisComentarios,
    DefinirOrdemComentarios(String),
    CarregarRespostasComentario(String),
    RespostasComentarioCarregadas {
        id_comentario: String,
        respostas: Result<youtube::PaginaComentarios, String>,
        anexar: bool,
    },
    AlternarDescricao,
    AbrirCanalAtual,
    VoltarLista,
    BuscarAtualizacao,
    MostrarUsoApi,
    MostrarDiagnostico,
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
        let volume_inicial = prefs.volume.unwrap_or(100.0).clamp(0.0, 130.0);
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
        let pulo_segundos = match prefs.pulo_segundos.unwrap_or(5) {
            10 => 10,
            15 => 15,
            30 => 30,
            _ => 5,
        };
        let legendas_ativo = prefs.legendas.unwrap_or(false);
        let legenda_idioma = prefs.legenda_idioma.clone();
        barra.volume.set_value(volume_inicial);
        barra.autoplay.set_active(autoplay_ativo);
        barra.check_legendas.set_active(legendas_ativo);

        let mut model = JanelaPrincipal {
            cabecalho: "Em alta no Brasil".to_string(),
            geracao: 0,
            topo: widgets.topo,
            grade: widgets.grade,
            rolagem: widgets.rolagem,
            estado: widgets.estado,
            filtros: widgets.filtros,
            historico_barra: widgets.historico_barra,
            historico_busca: widgets.historico_busca,
            categorias_dropdown: widgets.categorias_dropdown.clone(),
            cabecalho_canal: widgets.cabecalho_canal,
            canal_avatar: widgets.canal_avatar,
            canal_avatar_imagem: widgets.canal_avatar_imagem,
            canal_titulo: widgets.canal_titulo,
            canal_detalhe: widgets.canal_detalhe,
            canal_descricao: widgets.canal_descricao,
            botao_inscrever_canal: widgets.botao_inscrever_canal,
            coluna_direita: widgets.coluna_direita,
            titulo_lateral: widgets.titulo_lateral,
            lista_lateral: widgets.lista_lateral,
            modo_player: false,
            barra,
            video_atual: None,
            video_hist_id: None,
            video_atual_resumo: None,
            posicao_atual: None,
            ultima_gravacao_posicao: std::time::Instant::now(),
            tentativas_reproducao: 0,
            url_atual: None,
            legendas_ativo,
            legenda_idioma,
            geracao_legendas: 0,
            geracao_lista_legendas: 0,
            canal_atual: None,
            canal_atual_uploads: None,
            modo_playlists_canal: false,
            modo_inscricoes: false,
            observador_player: None,
            modo_fila: false,
            segmentos: Vec::new(),
            ultimo_salto: None,
            janela: root.clone(),
            area_video: widgets.area_video,
            revelador_video: widgets.revelador_video,
            video_embutido: None,
            video_recolhido: Cell::new(false),
            video_ocioso: Cell::new(true),
            painel_assistindo: widgets.painel_assistindo,
            detalhe_titulo: widgets.detalhe_titulo,
            detalhe_meta: widgets.detalhe_meta,
            detalhe_curtidas: widgets.detalhe_curtidas,
            detalhe_descricao: widgets.detalhe_descricao,
            capitulos_box: widgets.capitulos_box,
            capitulos: Vec::new(),
            capitulo_ativo_indice: None,
            comentarios_status: widgets.comentarios_status,
            comentarios_box: widgets.comentarios_box,
            botao_mais_comentarios: widgets.botao_mais_comentarios,
            descricao_completa: String::new(),
            descricao_expandida: false,
            botao_toggle_descricao: widgets.botao_toggle_descricao,
            comentarios_proxima_pagina: None,
            comentarios_ordem: "relevance".to_string(),
            caixas_respostas: std::collections::HashMap::new(),
            proximas_paginas_respostas: std::collections::HashMap::new(),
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
            miniaturas: Vec::new(),
            cartoes: Vec::new(),
            colunas: COLUNAS_PADRAO,
            altura_miniatura: 0,
            fotos_aplicadas: Rc::new(RefCell::new(Vec::new())),
            geracao_miniaturas: Rc::new(Cell::new(0)),
            carregando_mais_geracao: 0,
            barra_lateral: widgets.barra_lateral.clone(),
            rotulos_laterais: widgets.rotulos_laterais.clone(),
            nav_inicio: widgets.nav_inicio.clone(),
            nav_inscricoes: widgets.nav_inscricoes.clone(),
            nav_fila: widgets.nav_fila.clone(),
            nav_historico: widgets.nav_historico.clone(),
            barra_lateral_recolhida: prefs.barra_lateral_recolhida.unwrap_or(false),
            botao_mais: widgets.botao_mais,
            carregando_mais: false,
            ordem_busca: prefs
                .ordem_busca
                .clone()
                .unwrap_or_else(|| "relevance".to_string()),
            duracao_busca: prefs
                .duracao_busca
                .clone()
                .unwrap_or_else(|| "any".to_string()),
            ao_vivo_busca: prefs.ao_vivo_busca.unwrap_or(false),
            definicao_busca: prefs
                .definicao_busca
                .clone()
                .unwrap_or_else(|| "any".to_string()),
            legenda_busca: prefs.legenda_busca.unwrap_or(false),
            incorporavel_busca: prefs.incorporavel_busca.unwrap_or(false),
            tipo_busca: "video".to_string(),
            periodo_busca: prefs
                .periodo_busca
                .clone()
                .unwrap_or_else(|| "any".to_string()),
            categoria: None,
            categorias_ids: Vec::new(),
            fila: Vec::new(),
            fila_manual: biblioteca::carregar_fila(),
            regiao,
            idioma,
            posicao_rolagem: 0.0,
            autoplay_ativo,
            qualidade,
            velocidade,
            repetir,
            pulo_segundos,
            ultimo_pulo_em: std::time::Instant::now() - std::time::Duration::from_secs(1),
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
                    let _ = sender_ativo.input_sender().send(Mensagem::FecharSugestoes);
                }
            });

        // Mantém ícone e layout sincronizados com a tela cheia (inclusive F11).
        let sender_fs = sender.clone();
        model
            .janela
            .connect_notify_local(Some("fullscreened"), move |_, _| {
                let _ = sender_fs.input_sender().send(Mensagem::AtualizarTelaCheia);
            });

        // A alocação dos widgets não emite `notify::width`/`height` (essas não
        // são propriedades do GtkWidget). O sinal de layout da GdkSurface avisa
        // quando a janela muda de tamanho; o idle espera o GTK realocar os filhos
        // antes de medir a área do vídeo e a grade.
        let sender_layout = sender.clone();
        root.connect_realize(move |janela| {
            let Some(surface) = janela.surface() else {
                return;
            };
            let sender_layout = sender_layout.clone();
            surface.connect_layout(move |_, _, _| {
                let sender = sender_layout.clone();
                gtk::glib::timeout_add_local_once(Duration::from_millis(30), move || {
                    let _ = sender.input_sender().send(Mensagem::AjustarVideo);
                    let _ = sender.input_sender().send(Mensagem::ReflowGrade);
                });
            });
        });

        let sender_eventos = sender.clone();
        model.observador_player = Some(player::iniciar_observador(move |evento| {
            // Ignora eventos se o componente já foi encerrado (evita panic).
            let _ = sender_eventos.input_sender().send(Mensagem::Evento(evento));
        }));

        let _ = sender.input_sender().send(Mensagem::CarregarTendencias);

        model.aplicar_estado_barra_lateral();

        // Atalhos de teclado estilo YouTube (ativos quando não está digitando).
        let controller = gtk::EventControllerKey::new();
        let sender_keys = sender.clone();
        let janela_keys = root.clone();
        controller.connect_key_pressed(move |_, key, _keycode, state| {
            if let Some(foco) = gtk::prelude::GtkWindowExt::focus(&janela_keys) {
                if foco.is::<gtk::Text>()
                    || foco.is::<gtk::Editable>()
                    || foco.is::<gtk::SpinButton>()
                {
                    return gtk::glib::Propagation::Proceed;
                }
                // Evita conflito com ativação padrão de botões/menus por teclado.
                if foco.is::<gtk::Button>()
                    || foco.is::<gtk::ToggleButton>()
                    || foco.is::<gtk::MenuButton>()
                {
                    // Permite atalhos de mídia mesmo com foco em botão.
                    // (Space/Enter continuam podendo ativar o botão via GTK.)
                }
            }
            if state.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                || state.contains(gtk::gdk::ModifierType::ALT_MASK)
            {
                return gtk::glib::Propagation::Proceed;
            }
            use gtk::gdk::Key;
            match key {
                Key::k | Key::K | Key::space => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::AlternarPausa);
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::j | Key::J => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::BuscarRelativo(-10.0));
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::l | Key::L => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::BuscarRelativo(10.0));
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::Left => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::PularAtras);
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::Right => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::PularFrente);
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::Up => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::AjustarVolume(5.0));
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::Down => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::AjustarVolume(-5.0));
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::m | Key::M => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::AlternarMudo);
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::f | Key::F => {
                    enviar(&sender_keys, Mensagem::AlternarTelaCheia);
                    return gtk::glib::Propagation::Stop;
                }
                Key::_0 | Key::KP_0 | Key::Home => {
                    if crate::player::mpv_ativo() {
                        enviar(&sender_keys, Mensagem::IrPara(0.0));
                        return gtk::glib::Propagation::Stop;
                    }
                }
                Key::End => {
                    // sem duração conhecida aqui; ignora
                }
                _ => {}
            }
            gtk::glib::Propagation::Proceed
        });
        root.add_controller(controller);

        // Carrega categorias da API em segundo plano (para filtro de tendências).
        let sender_cat = sender.clone();
        let idioma_categorias = model.idioma.clone();
        std::thread::spawn(move || {
            if let Ok(categorias) =
                youtube::categorias_video(youtube::REGIAO_PADRAO, &idioma_categorias)
            {
                let _ = sender_cat
                    .input_sender()
                    .send(Mensagem::CategoriasCarregadas(categorias));
            }
        });

        ComponentParts { model, widgets: () }
    }

    fn update(&mut self, mensagem: Self::Input, sender: ComponentSender<Self>) {
        self.processar(mensagem, sender);
    }
}

/// Envia uma mensagem para o componente sem entrar em pânico caso ele já
/// tenha sido encerrado (por exemplo, eventos atrasados do player).
fn enviar(sender: &ComponentSender<JanelaPrincipal>, mensagem: Mensagem) {
    let _ = sender.input_sender().send(mensagem);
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

mod ajustes;
mod atualizacoes;
mod barra;
mod cartoes;
mod construcao;
mod dialogos;
mod player_ui;
mod resultados;
mod sugestoes_ui;
mod topo;

use self::ajustes::*;
use self::barra::*;
use self::cartoes::*;
use self::construcao::*;
use self::dialogos::*;
use self::sugestoes_ui::*;
use self::topo::*;

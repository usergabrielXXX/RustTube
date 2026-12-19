// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use crate::erro::Erro;
use crate::player::EventoPlayer;
use crate::video::VideoResumo;
use crate::{
    biblioteca, embutido, fonte, formato, player, sponsorblock, sugestoes, youtube, ytdlp,
};
use qmetaobject::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

mod ajustes;
mod apoio;
mod dialogo_ops;
mod listas;
mod reproducao;
mod serializacao;
mod sugestoes_ops;

#[allow(unused_imports)]
pub(super) use self::ajustes::*;
#[allow(unused_imports)]
pub(super) use self::apoio::*;

/// Número de colunas da grade de vídeos (layout estável).
#[allow(dead_code)]
const COLUNAS_PADRAO: usize = 3;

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

#[derive(Clone, Debug)]
struct GeometriaVideo {
    x: f64,
    y: f64,
    largura: f64,
    altura: f64,
    escala: f64,
}

#[derive(Clone, Debug)]
struct RetomarPendente {
    url: String,
    titulo: String,
    canal: Option<String>,
    segundos: u64,
}

#[derive(Clone, Debug, Default)]
struct EstadoRespostas {
    itens: Vec<youtube::ComentarioVideo>,
    proxima: Option<String>,
    rotulo: String,
    visivel: bool,
    sensivel: bool,
    aberto: bool,
}

#[allow(dead_code)]
struct Dados {
    iniciado: bool,
    /// Texto atual do campo de busca (inclui edições locais ainda não aceitas).
    termo_entrada: String,
    geracao: u64,
    consulta: Consulta,
    proxima_pagina: Option<String>,
    carregando_mais: bool,
    carregando_mais_geracao: u64,
    videos: Vec<VideoResumo>,
    canais_resultados: Vec<youtube::CanalResumo>,
    playlists_resultados: Vec<youtube::PlaylistResumo>,
    inscricoes_lista: Vec<biblioteca::Inscricao>,
    secoes_lista: Vec<(String, String, String)>,
    modo_fila: bool,
    modo_inscricoes: bool,
    modo_secoes: bool,
    modo_playlists_canal: bool,
    modo_historico: bool,
    resultado_tipo: String,
    historico_filtro: String,

    canal_atual: Option<String>,
    canal_atual_uploads: Option<String>,
    canal_info: Option<youtube::CanalResumo>,
    canal_visivel: bool,

    video_atual: Option<String>,
    video_hist_id: Option<String>,
    video_atual_resumo: Option<VideoResumo>,
    posicao_atual: Option<(u64, Option<u64>)>,
    ultima_gravacao_posicao: Instant,
    tentativas_reproducao: u8,
    url_atual: Option<String>,
    legendas_ativo: bool,
    legenda_idioma: Option<String>,
    geracao_legendas: u64,
    geracao_lista_legendas: u64,
    segmentos: Vec<sponsorblock::Segmento>,
    ultimo_salto: Option<f64>,
    observador_player: Option<player::ObservadorPlayer>,
    video_embutido: Option<embutido::JanelaVideo>,
    geometria_video: Option<GeometriaVideo>,
    video_ocioso: bool,
    aspecto_video: Option<f64>,
    panscan_pedido: Option<bool>,
    panscan_tx: Option<std::sync::mpsc::Sender<bool>>,

    painel_titulo: String,
    painel_meta: String,
    painel_curtidas: String,
    descricao_completa: String,
    descricao_expandida: bool,
    capitulos: Vec<(f64, String)>,
    capitulo_ativo: Option<usize>,

    comentarios: Vec<youtube::ComentarioVideo>,
    comentarios_status: String,
    comentarios_status_visivel: bool,
    comentarios_proxima_pagina: Option<String>,
    comentarios_ordem: String,
    comentarios_mais_visivel: bool,
    comentarios_mais_sensivel: bool,
    respostas_comentarios: HashMap<String, EstadoRespostas>,

    pausado: bool,
    posicao: f64,
    duracao: Option<f64>,
    tempo_texto: String,
    carregando_video: bool,
    ajustando_barra: bool,
    volume_atual: f64,
    volume_antes_mudo: f64,
    sponsorblock_ativo: bool,

    fila: Vec<VideoResumo>,
    fila_manual: Vec<VideoResumo>,
    regiao: String,
    idioma: String,
    autoplay_ativo: bool,
    qualidade: String,
    velocidade: f64,
    repetir: bool,
    pulo_segundos: u32,
    ultimo_pulo_em: Instant,

    sugestoes: Vec<Sugestao>,
    geracao_sugestoes: u64,
    debounce_sugestoes: u64,

    categorias: Vec<youtube::CategoriaVideo>,
    categorias_ids: Vec<String>,
    ordem_busca: String,
    duracao_busca: String,
    ao_vivo_busca: bool,
    definicao_busca: String,
    legenda_busca: bool,
    incorporavel_busca: bool,
    tipo_busca: String,
    periodo_busca: String,
    categoria: Option<String>,

    // Diálogos
    retomar_pendente: Option<RetomarPendente>,
    config_regioes: Vec<youtube::ItemI18n>,
    config_idiomas: Vec<youtube::ItemI18n>,
    config_carregando: bool,
    config_status: String,
    inscricoes_dialogo: Vec<biblioteca::Inscricao>,
    inscricoes_status: String,
    inscricoes_status_erro: bool,
    inscricoes_input_seq: i32,
    diagnostico_texto: String,
    diagnostico_carregando: bool,
    diagnostico_copiado: bool,
    legendas_faixas: Vec<ytdlp::LegendaIdioma>,

    download_url: String,
    download_titulo: String,
    download_destino: String,
    download_modo: String,
    download_qualidade: String,
    download_status: String,
    download_progresso: f64,
    download_em_andamento: bool,
    download_concluido: bool,
    download_geracao: u64,
    download_processo: Arc<Mutex<Option<std::process::Child>>>,
    download_cancelado: Arc<AtomicBool>,
}

impl Drop for Dados {
    fn drop(&mut self) {
        // Se o app for encerrado com um download em andamento, não deixa o
        // `yt-dlp` órfão rodando em segundo plano.
        let mut guard = self
            .download_processo
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(child) = guard.as_mut() {
            let _ = child.kill();
        }
        // Fechar a janela também precisa encerrar o mpv (roda com `--idle=yes`).
        if player::sair().is_err() {
            player::encerrar_mpv_orfaos();
        }
    }
}

impl Default for Dados {
    fn default() -> Self {
        Self {
            iniciado: false,
            termo_entrada: String::new(),
            geracao: 0,
            consulta: Consulta::Tendencias,
            proxima_pagina: None,
            carregando_mais: false,
            carregando_mais_geracao: 0,
            videos: Vec::new(),
            canais_resultados: Vec::new(),
            playlists_resultados: Vec::new(),
            inscricoes_lista: Vec::new(),
            secoes_lista: Vec::new(),
            modo_fila: false,
            modo_inscricoes: false,
            modo_secoes: false,
            modo_playlists_canal: false,
            modo_historico: false,
            resultado_tipo: "videos".to_string(),
            historico_filtro: String::new(),
            canal_atual: None,
            canal_atual_uploads: None,
            canal_info: None,
            canal_visivel: false,
            video_atual: None,
            video_hist_id: None,
            video_atual_resumo: None,
            posicao_atual: None,
            ultima_gravacao_posicao: Instant::now(),
            tentativas_reproducao: 0,
            url_atual: None,
            legendas_ativo: false,
            legenda_idioma: None,
            geracao_legendas: 0,
            geracao_lista_legendas: 0,
            segmentos: Vec::new(),
            ultimo_salto: None,
            observador_player: None,
            video_embutido: None,
            geometria_video: None,
            video_ocioso: true,
            aspecto_video: None,
            panscan_pedido: None,
            panscan_tx: None,
            painel_titulo: "Selecione um vídeo".to_string(),
            painel_meta: String::new(),
            painel_curtidas: String::new(),
            descricao_completa: String::new(),
            descricao_expandida: false,
            capitulos: Vec::new(),
            capitulo_ativo: None,
            comentarios: Vec::new(),
            comentarios_status: String::new(),
            comentarios_status_visivel: false,
            comentarios_proxima_pagina: None,
            comentarios_ordem: "relevance".to_string(),
            comentarios_mais_visivel: false,
            comentarios_mais_sensivel: true,
            respostas_comentarios: HashMap::new(),
            pausado: false,
            posicao: 0.0,
            duracao: None,
            tempo_texto: "0:00 / --:--".to_string(),
            carregando_video: false,
            ajustando_barra: false,
            volume_atual: 100.0,
            volume_antes_mudo: 100.0,
            sponsorblock_ativo: true,
            fila: Vec::new(),
            fila_manual: Vec::new(),
            regiao: "BR".to_string(),
            idioma: "pt_BR".to_string(),
            autoplay_ativo: true,
            qualidade: "auto".to_string(),
            velocidade: 1.0,
            repetir: false,
            pulo_segundos: 5,
            ultimo_pulo_em: Instant::now() - Duration::from_secs(1),
            sugestoes: Vec::new(),
            geracao_sugestoes: 0,
            debounce_sugestoes: 0,
            categorias: Vec::new(),
            categorias_ids: Vec::new(),
            ordem_busca: "relevance".to_string(),
            duracao_busca: "any".to_string(),
            ao_vivo_busca: false,
            definicao_busca: "any".to_string(),
            legenda_busca: false,
            incorporavel_busca: false,
            tipo_busca: "video".to_string(),
            periodo_busca: "any".to_string(),
            categoria: None,
            retomar_pendente: None,
            config_regioes: Vec::new(),
            config_idiomas: Vec::new(),
            config_carregando: false,
            config_status: String::new(),
            inscricoes_dialogo: Vec::new(),
            inscricoes_status: String::new(),
            inscricoes_status_erro: false,
            inscricoes_input_seq: 0,
            diagnostico_texto: String::new(),
            diagnostico_carregando: false,
            diagnostico_copiado: false,
            legendas_faixas: Vec::new(),

            download_url: String::new(),
            download_titulo: String::new(),
            download_destino: String::new(),
            download_modo: "video".to_string(),
            download_qualidade: "720".to_string(),
            download_status: String::new(),
            download_progresso: 0.0,
            download_em_andamento: false,
            download_concluido: false,
            download_geracao: 0,
            download_processo: Arc::new(Mutex::new(None)),
            download_cancelado: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[derive(QObject, Default)]
struct Backend {
    base: qt_base_class!(trait QObject),

    cabecalho: qt_property!(QString; NOTIFY cabecalho_changed),
    cabecalho_changed: qt_signal!(),
    estado: qt_property!(QString; NOTIFY estado_changed),
    estado_changed: qt_signal!(),
    estado_erro: qt_property!(bool; NOTIFY estado_erro_changed),
    estado_erro_changed: qt_signal!(),
    modo_conteudo: qt_property!(QString; NOTIFY modo_conteudo_changed),
    modo_conteudo_changed: qt_signal!(),
    tem_mais: qt_property!(bool; NOTIFY tem_mais_changed),
    tem_mais_changed: qt_signal!(),
    nav_ativo: qt_property!(QString; NOTIFY nav_ativo_changed),
    nav_ativo_changed: qt_signal!(),
    barra_recolhida: qt_property!(bool; NOTIFY barra_recolhida_changed),
    barra_recolhida_changed: qt_signal!(),
    modo_player: qt_property!(bool; NOTIFY modo_player_changed),
    modo_player_changed: qt_signal!(),
    video_recolhido: qt_property!(bool; NOTIFY video_recolhido_changed),
    video_recolhido_changed: qt_signal!(),
    video_visivel: qt_property!(bool; NOTIFY video_visivel_changed),
    video_visivel_changed: qt_signal!(),
    barra_visivel: qt_property!(bool; NOTIFY barra_visivel_changed),
    barra_visivel_changed: qt_signal!(),
    texto_busca: qt_property!(QString; NOTIFY texto_busca_changed),
    texto_busca_changed: qt_signal!(),
    sugestoes_visiveis: qt_property!(bool; NOTIFY sugestoes_visiveis_changed),
    sugestoes_visiveis_changed: qt_signal!(),
    toast_texto: qt_property!(QString; NOTIFY toast_texto_changed),
    toast_texto_changed: qt_signal!(),
    toast_seq: qt_property!(i32; NOTIFY toast_seq_changed),
    toast_seq_changed: qt_signal!(),
    dialogo_aberto: qt_property!(QString; NOTIFY dialogo_aberto_changed),
    dialogo_aberto_changed: qt_signal!(),
    tela_cheia: qt_property!(bool; NOTIFY tela_cheia_changed),
    tela_cheia_changed: qt_signal!(),
    miniaturas_versao: qt_property!(i32; NOTIFY miniaturas_versao_changed),
    miniaturas_versao_changed: qt_signal!(),
    historico_visivel: qt_property!(bool; NOTIFY historico_visivel_changed),
    historico_visivel_changed: qt_signal!(),
    foco_busca_seq: qt_property!(i32; NOTIFY foco_busca_seq_changed),
    foco_busca_seq_changed: qt_signal!(),
    historico_limpar_seq: qt_property!(i32; NOTIFY historico_limpar_seq_changed),
    historico_limpar_seq_changed: qt_signal!(),
    mouse_ativo_seq: qt_property!(i32; NOTIFY mouse_ativo_seq_changed),
    mouse_ativo_seq_changed: qt_signal!(),

    itens_json: qt_property!(QString; NOTIFY itens_json_changed),
    itens_json_changed: qt_signal!(),
    filtros_json: qt_property!(QString; NOTIFY filtros_json_changed),
    filtros_json_changed: qt_signal!(),
    canal_json: qt_property!(QString; NOTIFY canal_json_changed),
    canal_json_changed: qt_signal!(),
    player_json: qt_property!(QString; NOTIFY player_json_changed),
    player_json_changed: qt_signal!(),
    detalhes_json: qt_property!(QString; NOTIFY detalhes_json_changed),
    detalhes_json_changed: qt_signal!(),
    comentarios_json: qt_property!(QString; NOTIFY comentarios_json_changed),
    comentarios_json_changed: qt_signal!(),
    lateral_json: qt_property!(QString; NOTIFY lateral_json_changed),
    lateral_json_changed: qt_signal!(),
    sugestoes_json: qt_property!(QString; NOTIFY sugestoes_json_changed),
    sugestoes_json_changed: qt_signal!(),
    dialogo_json: qt_property!(QString; NOTIFY dialogo_json_changed),
    dialogo_json_changed: qt_signal!(),

    iniciar: qt_method!(fn(&mut self)),
    buscar: qt_method!(fn(&mut self, termo: QString)),
    texto_busca_editado: qt_method!(fn(&mut self, texto: QString)),
    mostrar_sugestoes: qt_method!(fn(&mut self)),
    fechar_sugestoes: qt_method!(fn(&mut self)),
    aceitar_sugestao: qt_method!(fn(&mut self, texto: QString)),
    remover_busca_recente: qt_method!(fn(&mut self, texto: QString)),
    carregar_tendencias: qt_method!(fn(&mut self)),
    carregar_mais: qt_method!(fn(&mut self)),
    alternar_barra_lateral: qt_method!(fn(&mut self)),
    abrir_video: qt_method!(fn(&mut self, url: QString, titulo: QString, canal: QString)),
    voltar_ao_player: qt_method!(fn(&mut self)),
    abrir_canal: qt_method!(fn(&mut self, canal_id: QString)),
    abrir_playlist: qt_method!(fn(&mut self, lista: QString)),
    abrir_canal_atual: qt_method!(fn(&mut self)),
    mostrar_uploads_canal: qt_method!(fn(&mut self)),
    mostrar_populares_canal: qt_method!(fn(&mut self)),
    mostrar_playlists_canal: qt_method!(fn(&mut self)),
    mostrar_secoes_canal: qt_method!(fn(&mut self)),
    inscrever_canal_atual: qt_method!(fn(&mut self)),
    recomecar_video: qt_method!(fn(&mut self)),
    alternar_pausa: qt_method!(fn(&mut self)),
    alternar_mudo: qt_method!(fn(&mut self)),
    definir_autoplay: qt_method!(fn(&mut self, ativo: bool)),
    definir_legendas: qt_method!(fn(&mut self, ativo: bool)),
    abrir_dialogo_legendas: qt_method!(fn(&mut self)),
    definir_idioma_legenda: qt_method!(fn(&mut self, codigo: QString)),
    rolar_comentarios: qt_method!(fn(&mut self, valor: f64)),
    alternar_video: qt_method!(fn(&mut self)),
    iniciar_ajuste_barra: qt_method!(fn(&mut self)),
    finalizar_ajuste_barra: qt_method!(fn(&mut self, segundos: f64)),
    ajustar_volume: qt_method!(fn(&mut self, delta: f64)),
    definir_volume: qt_method!(fn(&mut self, valor: f64)),
    mover: qt_method!(fn(&mut self, segundos: f64)),
    buscar_relativo: qt_method!(fn(&mut self, segundos: f64)),
    pular_atras: qt_method!(fn(&mut self)),
    pular_frente: qt_method!(fn(&mut self)),
    ir_para: qt_method!(fn(&mut self, segundos: f64)),
    ir_para_capitulo: qt_method!(fn(&mut self, segundos: f64)),
    definir_pulo_segundos: qt_method!(fn(&mut self, segundos: i32)),
    parar: qt_method!(fn(&mut self)),
    definir_qualidade: qt_method!(fn(&mut self, qualidade: QString)),
    definir_velocidade: qt_method!(fn(&mut self, velocidade: f64)),
    alternar_repeticao: qt_method!(fn(&mut self, ativa: bool)),
    alternar_sponsorblock: qt_method!(fn(&mut self)),
    alternar_tela_cheia: qt_method!(fn(&mut self)),
    sincronizar_tela_cheia: qt_method!(fn(&mut self, cheia: bool)),
    definir_geometria_video:
        qt_method!(fn(&mut self, x: f64, y: f64, largura: f64, altura: f64, escala: f64)),
    definir_cursor_oculto: qt_method!(fn(&mut self, oculto: bool)),
    mostrar_fila: qt_method!(fn(&mut self)),
    adicionar_fila: qt_method!(fn(&mut self, id: QString)),
    enfileirar_atual: qt_method!(fn(&mut self)),
    remover_fila: qt_method!(fn(&mut self, id: QString)),
    mover_fila: qt_method!(fn(&mut self, id: QString, para_cima: bool)),
    limpar_fila: qt_method!(fn(&mut self)),
    mostrar_historico: qt_method!(fn(&mut self)),
    filtrar_historico: qt_method!(fn(&mut self, texto: QString)),
    remover_do_historico: qt_method!(fn(&mut self, id: QString)),
    abrir_limpar_historico: qt_method!(fn(&mut self)),
    confirmar_limpar_historico: qt_method!(fn(&mut self)),
    mostrar_inscricoes: qt_method!(fn(&mut self)),
    mostrar_videos_inscricoes: qt_method!(fn(&mut self)),
    mostrar_feed_inscricao:
        qt_method!(fn(&mut self, nome: QString, feed: QString, canal_id: QString)),
    remover_inscricao_pagina: qt_method!(fn(&mut self, id: QString)),
    abrir_gerenciar_inscricoes: qt_method!(fn(&mut self)),
    definir_filtro_ordem: qt_method!(fn(&mut self, valor: QString)),
    definir_filtro_duracao: qt_method!(fn(&mut self, valor: QString)),
    definir_filtro_ao_vivo: qt_method!(fn(&mut self, ativo: bool)),
    definir_filtro_definicao: qt_method!(fn(&mut self, valor: QString)),
    definir_filtro_legenda: qt_method!(fn(&mut self, ativo: bool)),
    definir_filtro_incorporavel: qt_method!(fn(&mut self, ativo: bool)),
    definir_filtro_tipo: qt_method!(fn(&mut self, valor: QString)),
    definir_filtro_periodo: qt_method!(fn(&mut self, valor: QString)),
    definir_categoria_indice: qt_method!(fn(&mut self, indice: i32)),
    tocar_fila: qt_method!(fn(&mut self)),
    alternar_descricao: qt_method!(fn(&mut self)),
    carregar_mais_comentarios: qt_method!(fn(&mut self)),
    definir_ordem_comentarios: qt_method!(fn(&mut self, ordem: QString)),
    carregar_respostas_comentario: qt_method!(fn(&mut self, id: QString)),
    abrir_configuracoes: qt_method!(fn(&mut self)),
    salvar_regiao_idioma: qt_method!(fn(&mut self, regiao: QString, idioma: QString)),
    abrir_pasta_config: qt_method!(fn(&mut self)),
    abrir_pasta_download: qt_method!(fn(&mut self)),
    abrir_uso_api: qt_method!(fn(&mut self)),
    abrir_diagnostico: qt_method!(fn(&mut self)),
    copiar_diagnostico: qt_method!(fn(&mut self)),
    abrir_como_atualizar: qt_method!(fn(&mut self)),
    abrir_sobre: qt_method!(fn(&mut self)),
    abrir_atalhos: qt_method!(fn(&mut self)),
    fechar_dialogo: qt_method!(fn(&mut self)),
    abrir_download_atual: qt_method!(fn(&mut self)),
    definir_download_modo: qt_method!(fn(&mut self, modo: QString)),
    definir_download_qualidade: qt_method!(fn(&mut self, qualidade: QString)),
    definir_download_destino: qt_method!(fn(&mut self, destino: QString)),
    iniciar_download: qt_method!(fn(&mut self)),
    cancelar_download: qt_method!(fn(&mut self)),
    adicionar_inscricao_dialogo: qt_method!(fn(&mut self, url: QString)),
    remover_inscricao_dialogo: qt_method!(fn(&mut self, id: QString)),
    retomar_continuar: qt_method!(fn(&mut self)),
    retomar_inicio: qt_method!(fn(&mut self)),
    abrir_log_mpv: qt_method!(fn(&mut self)),
    sair: qt_method!(fn(&mut self)),
    caminho_miniatura: qt_method!(fn(&self, id: QString) -> QString),

    d: Dados,
}

impl Backend {
    fn atualizar_estado(&mut self, texto: &str, erro: bool) {
        let texto = QString::from(texto);
        if self.estado != texto {
            self.estado = texto;
            self.estado_changed();
        }
        if self.estado_erro != erro {
            self.estado_erro = erro;
            self.estado_erro_changed();
        }
    }

    fn mostrar_erro(&mut self, prefixo: &str, erro: &Erro) {
        let mut texto = format!("{prefixo}: {erro}");
        if let Some(dica) = ytdlp::dica_para_erro(erro) {
            texto.push(' ');
            texto.push_str(dica);
        }
        self.atualizar_estado(&texto, true);
        eprintln!("{prefixo}: {erro}");
    }

    fn mostrar_toast(&mut self, texto: &str) {
        self.toast_texto = QString::from(texto);
        self.toast_texto_changed();
        self.toast_seq = self.toast_seq.wrapping_add(1);
        self.toast_seq_changed();
    }

    fn salvar_preferencias(&self) {
        let _ = biblioteca::salvar_preferencias(&biblioteca::Preferencias {
            volume: Some(self.d.volume_atual),
            sponsorblock: Some(self.d.sponsorblock_ativo),
            regiao: Some(self.d.regiao.clone()),
            idioma: Some(self.d.idioma.clone()),
            autoplay: Some(self.d.autoplay_ativo),
            qualidade: Some(self.d.qualidade.clone()),
            velocidade: Some(self.d.velocidade),
            repetir: Some(self.d.repetir),
            barra_lateral_recolhida: Some(self.barra_recolhida),
            pulo_segundos: Some(self.d.pulo_segundos),
            ordem_busca: Some(self.d.ordem_busca.clone()),
            duracao_busca: Some(self.d.duracao_busca.clone()),
            ao_vivo_busca: Some(self.d.ao_vivo_busca),
            definicao_busca: Some(self.d.definicao_busca.clone()),
            legenda_busca: Some(self.d.legenda_busca),
            incorporavel_busca: Some(self.d.incorporavel_busca),
            periodo_busca: Some(self.d.periodo_busca.clone()),
            legendas: Some(self.d.legendas_ativo),
            legenda_idioma: self.d.legenda_idioma.clone(),
            download_modo: Some(self.d.download_modo.clone()),
            download_qualidade: Some(self.d.download_qualidade.clone()),
            download_destino: Some(self.d.download_destino.clone()),
        });
    }

    /// Cria um callback seguro para voltar à thread do Qt a partir de outra thread.
    ///
    /// O callback pode ser chamado mais de uma vez (progresso/eventos), então
    /// usa `FnMut` em vez de consumir a closure na primeira chamada.
    fn retorno<T, F>(&self, mut f: F) -> impl Fn(T) + Send + Sync + Clone + 'static
    where
        T: Send + 'static,
        F: FnMut(&mut Backend, T) + 'static,
    {
        #[allow(clippy::borrow_deref_ref)]
        let qptr = QPointer::from(&*self);
        queued_callback(move |valor: T| {
            if let Some(pinned) = qptr.as_pinned() {
                let mut backend = pinned.borrow_mut();
                f(&mut backend, valor);
            }
        })
    }

    fn agendar<F>(&self, milissegundos: u64, f: F)
    where
        F: FnOnce(&mut Backend) + 'static,
    {
        #[allow(clippy::borrow_deref_ref)]
        let qptr = QPointer::from(&*self);
        let mut f = Some(f);
        let retorno = queued_callback(move |()| {
            if let Some(pinned) = qptr.as_pinned() {
                let mut backend = pinned.borrow_mut();
                if let Some(func) = f.take() {
                    func(&mut backend);
                }
            }
        });
        single_shot(Duration::from_millis(milissegundos), move || {
            retorno(());
        });
    }

    fn executar_controle<F>(&mut self, acao: F)
    where
        F: FnOnce() -> Result<(), Erro> + Send + 'static,
    {
        let retorno = self.retorno(|b, resultado: Result<(), Erro>| {
            if let Err(erro) = resultado {
                b.mostrar_erro("Falha no player", &erro);
            }
        });
        thread::spawn(move || {
            let resultado = acao();
            retorno(resultado);
        });
    }

    fn iniciar_impl(&mut self) {
        if self.d.iniciado {
            return;
        }
        self.d.iniciado = true;

        let prefs = biblioteca::carregar_preferencias();
        let volume_inicial = prefs.volume.unwrap_or(100.0).clamp(0.0, 130.0);
        self.d.sponsorblock_ativo = prefs.sponsorblock.unwrap_or(true);
        self.d.autoplay_ativo = prefs.autoplay.unwrap_or(true);
        self.d.regiao = prefs.regiao.clone().unwrap_or_else(|| "BR".to_string());
        self.d.idioma = prefs.idioma.clone().unwrap_or_else(|| "pt_BR".to_string());
        self.d.qualidade =
            normalizar_qualidade(prefs.qualidade.as_deref().unwrap_or("auto")).to_string();
        self.d.velocidade = prefs.velocidade.unwrap_or(1.0).clamp(0.25, 3.0);
        self.d.repetir = prefs.repetir.unwrap_or(false);
        self.d.pulo_segundos = match prefs.pulo_segundos.unwrap_or(5) {
            10 => 10,
            15 => 15,
            30 => 30,
            _ => 5,
        };
        self.d.legendas_ativo = prefs.legendas.unwrap_or(false);
        self.d.legenda_idioma = prefs.legenda_idioma.clone();
        self.d.download_modo =
            ytdlp::normalizar_modo_download(prefs.download_modo.as_deref().unwrap_or("video"))
                .to_string();
        self.d.download_qualidade = ytdlp::normalizar_qualidade_download(
            prefs.download_qualidade.as_deref().unwrap_or("720"),
        )
        .to_string();
        self.d.download_destino = prefs.download_destino.clone().unwrap_or_default();
        self.d.volume_atual = volume_inicial;
        self.d.volume_antes_mudo = if volume_inicial > 0.0 {
            volume_inicial
        } else {
            100.0
        };
        self.barra_recolhida = prefs.barra_lateral_recolhida.unwrap_or(false);
        self.barra_recolhida_changed();
        self.d.ordem_busca = prefs
            .ordem_busca
            .clone()
            .unwrap_or_else(|| "relevance".to_string());
        self.d.duracao_busca = prefs
            .duracao_busca
            .clone()
            .unwrap_or_else(|| "any".to_string());
        self.d.ao_vivo_busca = prefs.ao_vivo_busca.unwrap_or(false);
        self.d.definicao_busca = prefs
            .definicao_busca
            .clone()
            .unwrap_or_else(|| "any".to_string());
        self.d.legenda_busca = prefs.legenda_busca.unwrap_or(false);
        self.d.incorporavel_busca = prefs.incorporavel_busca.unwrap_or(false);
        self.d.periodo_busca = prefs
            .periodo_busca
            .clone()
            .unwrap_or_else(|| "any".to_string());
        self.d.fila_manual = biblioteca::carregar_fila();

        #[allow(clippy::borrow_deref_ref)]
        let qptr = QPointer::from(&*self);
        let retorno = queued_callback(move |evento: EventoPlayer| {
            if let Some(pinned) = qptr.as_pinned() {
                let mut backend = pinned.borrow_mut();
                backend.receber_evento_player(evento);
            }
        });
        self.d.observador_player = Some(player::iniciar_observador(retorno));

        self.emitir_filtros();
        self.emitir_player();
        self.emitir_canal();
        self.emitir_detalhes();
        self.emitir_comentarios();
        self.emitir_lateral();
        self.emitir_sugestoes();
        self.emitir_dialogo();

        self.carregar_tendencias_impl();

        // Carrega categorias da API em segundo plano.
        let idioma = self.d.idioma.clone();
        let retorno_cat = self.retorno(|b, categorias: Vec<youtube::CategoriaVideo>| {
            b.d.categorias_ids = categorias.iter().map(|c| c.id.clone()).collect();
            b.d.categorias = categorias;
            b.d.categoria = None;
            b.emitir_filtros();
        });
        thread::spawn(move || {
            if let Ok(categorias) = youtube::categorias_video(youtube::REGIAO_PADRAO, &idioma) {
                retorno_cat(categorias);
            }
        });
    }

    fn caminho_miniatura_impl(&self, id: &str) -> String {
        let caminho = youtube::caminho_miniatura(id);
        if caminho.is_file() {
            caminho.to_string_lossy().to_string()
        } else {
            String::new()
        }
    }
}

fn _manter_ajustes_em_uso() {
    let _ = normalizar_qualidade("auto");
    let _ = rotulo_qualidade("auto");
    let _ = indice_qualidade("auto");
    let _ = qualidade_do_indice(0);
    let _ = rotulo_velocidade(1.0);
    let _ = indice_velocidade(1.0);
    let _ = velocidade_do_indice(0);
}

fn _manter_apoio_em_uso() {
    let _ = (
        colunas_para_largura(0),
        realcar_html("", ""),
        extrair_parametro_url("", ""),
        inicial(""),
        classe_avatar(0),
        partes_meta(&VideoResumo {
            id: String::new(),
            titulo: String::new(),
            canal: None,
            canal_id: None,
            duracao_segundos: None,
            visualizacoes: None,
            publicado_em: None,
            ao_vivo: false,
            url: String::new(),
            miniatura: None,
            descricao: None,
            curtidas: None,
            contagem_comentarios: None,
            legendas: false,
            hd: false,
            incorporavel: None,
            espectadores_ao_vivo: None,
            restricao_regional: None,
            idioma: None,
            licenca: None,
            categoria_id: None,
            conteudo_sintetico: None,
        }),
        buscas_compativeis(""),
        sugestoes::LIMITE_EXIBICAO,
        formato::duracao(None),
    );
}

qrc!(registrar_recursos,
    "gui/qml" as "qml" {
        "Main.qml",
        "AvatarCircular.qml",
        "ToastAviso.qml",
        "DialogosOverlay.qml",
        "qtquickcontrols2.conf",
    },
    "assets" as "qml/assets" {
        "rustacean-play.png",
    }
);

/// Abre a janela principal do RustTube.
pub fn executar() -> Result<(), Erro> {
    registrar_recursos();
    let backend = RefCell::new(Backend::default());
    let mut engine = QmlEngine::new();
    // Captura a plataforma Qt na thread principal antes de qualquer consulta
    // feita por threads de fundo (ex.: relatório de diagnóstico).
    let _ = embutido::plataforma_qt();
    unsafe {
        engine.set_object_property("backend".into(), QObjectPinned::new(&backend));
    }
    engine.load_url(QUrl::from(QString::from("qrc:/qml/Main.qml")));
    engine.exec();
    Ok(())
}

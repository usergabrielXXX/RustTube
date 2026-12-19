// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

use super::*;
use serde_json::{json, Value};

pub(super) fn caminho_para_url(caminho: &std::path::Path) -> String {
    if caminho.is_file() {
        format!("file://{}", caminho.to_string_lossy())
    } else {
        String::new()
    }
}

fn miniatura_video(video: &VideoResumo) -> String {
    let caminho = youtube::caminho_miniatura(&video.id);
    if caminho.is_file() {
        format!("file://{}", caminho.to_string_lossy())
    } else {
        video.miniatura.clone().unwrap_or_default()
    }
}

fn normalizar_codigo_idioma(codigo: &str) -> String {
    codigo.trim().to_ascii_lowercase().replace('_', "-")
}

fn indice_item_i18n(lista: &[youtube::ItemI18n], atual: &str) -> usize {
    let alvo = normalizar_codigo_idioma(atual);
    if let Some(i) = lista
        .iter()
        .position(|item| normalizar_codigo_idioma(&item.codigo) == alvo)
    {
        return i;
    }
    let base = alvo.split('-').next().unwrap_or("");
    if let Some(i) = lista
        .iter()
        .position(|item| normalizar_codigo_idioma(&item.codigo) == base)
    {
        return i;
    }
    lista
        .iter()
        .position(|item| {
            normalizar_codigo_idioma(&item.codigo)
                .split('-')
                .next()
                .is_some_and(|lang| lang == base)
        })
        .unwrap_or(0)
}

fn rotulo_retomar(posicao: Option<u64>) -> String {
    match posicao {
        Some(segundos) => format!("Continuar de {}", formato::duracao(Some(segundos))),
        None => String::new(),
    }
}

impl Backend {
    pub(super) fn definir_modo_player_estado(&mut self, ativo: bool) {
        if self.modo_player != ativo {
            self.modo_player = ativo;
            self.modo_player_changed();
        }
        self.sincronizar_video_visivel();
        self.ajustar_video_embutido();
        self.emitir_filtros();
    }

    pub(super) fn definir_recolhido_estado(&mut self, recolhido: bool) {
        if self.video_recolhido != recolhido {
            self.video_recolhido = recolhido;
            self.video_recolhido_changed();
        }
        self.sincronizar_video_visivel();
        self.ajustar_video_embutido();
    }

    pub(super) fn sincronizar_video_visivel(&mut self) {
        let visivel = self.modo_player && !self.video_recolhido;
        if self.video_visivel != visivel {
            self.video_visivel = visivel;
            self.video_visivel_changed();
        }
    }

    pub(super) fn definir_barra_visivel_estado(&mut self, visivel: bool) {
        if self.barra_visivel != visivel {
            self.barra_visivel = visivel;
            self.barra_visivel_changed();
        }
    }

    pub(super) fn definir_historico_visivel(&mut self, visivel: bool) {
        if self.historico_visivel != visivel {
            self.historico_visivel = visivel;
            self.historico_visivel_changed();
        }
    }

    pub(super) fn definir_cabecalho(&mut self, texto: &str) {
        let novo = QString::from(texto);
        if self.cabecalho != novo {
            self.cabecalho = novo;
            self.cabecalho_changed();
        }
    }

    pub(super) fn definir_nav(&mut self, ativo: Option<&str>) {
        let novo = QString::from(ativo.unwrap_or(""));
        if self.nav_ativo != novo {
            self.nav_ativo = novo;
            self.nav_ativo_changed();
        }
    }

    pub(super) fn definir_texto_busca(&mut self, texto: &str) {
        let novo = QString::from(texto);
        if self.texto_busca != novo {
            self.texto_busca = novo;
            self.texto_busca_changed();
        }
    }

    pub(super) fn video_item(
        &self,
        video: &VideoResumo,
        indice: usize,
        posicao: Option<u64>,
        removivel: bool,
        posicoes: &HashMap<String, biblioteca::PosicaoSalva>,
    ) -> Value {
        let posicao = posicao.or_else(|| posicoes.get(&video.id).map(|p| p.segundos));
        let canal = video.canal.clone().unwrap_or_default();
        let rotulo_canal = if canal.is_empty() {
            "canal desconhecido"
        } else {
            canal.as_str()
        };
        let mut selos = Vec::new();
        if video.hd {
            selos.push("HD");
        }
        if video.legendas {
            selos.push("CC");
        }
        let duracao = if video.ao_vivo {
            "AO VIVO".to_string()
        } else {
            match video.duracao_segundos {
                Some(segundos) => formato::duracao(Some(segundos)),
                None => String::new(),
            }
        };
        json!({
            "tipo": "video",
            "id": video.id,
            "url": video.url,
            "titulo": video.titulo,
            "canal": canal,
            "canal_id": video.canal_id.clone().unwrap_or_default(),
            "inicial": inicial(rotulo_canal),
            "avatar_classe": classe_avatar(indice),
            "miniatura": miniatura_video(video),
            "duracao": duracao,
            "ao_vivo": video.ao_vivo,
            "hd": video.hd,
            "legendas": video.legendas,
            "selos": selos,
            "meta": partes_meta(video).join(" • "),
            "retomar": rotulo_retomar(posicao),
            "removivel": removivel,
            "indice": indice,
        })
    }

    fn playlist_item(&self, playlist: &youtube::PlaylistResumo, indice: usize) -> Value {
        let quantidade_texto = match playlist.quantidade_videos {
            Some(qtd) => format!("{qtd} vídeos"),
            None => String::new(),
        };
        json!({
            "tipo": "playlist",
            "id": playlist.id,
            "titulo": playlist.titulo,
            "canal": playlist.canal.clone().unwrap_or_else(|| "Canal".to_string()),
            "quantidade": playlist.quantidade_videos.unwrap_or(0),
            "quantidade_texto": quantidade_texto,
            "indice": indice,
        })
    }

    fn canal_item(&self, canal: &youtube::CanalResumo, indice: usize) -> Value {
        let descricao = canal
            .descricao
            .as_deref()
            .map(str::trim)
            .filter(|texto| !texto.is_empty())
            .unwrap_or("Sem descrição pública.")
            .to_string();
        let avatar = youtube::caminho_miniatura(&format!("avatar-{}", canal.id));
        json!({
            "tipo": "canal",
            "id": canal.id,
            "titulo": canal.titulo,
            "descricao": descricao,
            "avatar_caminho": caminho_para_url(&avatar),
            "inicial": inicial(&canal.titulo),
            "indice": indice,
        })
    }

    fn inscricao_item(&self, ins: &biblioteca::Inscricao, indice: usize) -> Value {
        let avatar = youtube::caminho_miniatura(&format!("avatar-{}", ins.id));
        json!({
            "tipo": "inscricao",
            "id": ins.id,
            "nome": ins.nome,
            "feed": ins.feed,
            "avatar_caminho": caminho_para_url(&avatar),
            "inicial": inicial(&ins.nome),
            "avatar_classe": classe_avatar(indice),
            "indice": indice,
        })
    }

    fn secao_item(&self, (id, titulo, tipo): &(String, String, String), indice: usize) -> Value {
        json!({
            "tipo": "secao",
            "texto": format!("{titulo} — {tipo}"),
            "tipo_secao": tipo,
            "titulo": titulo,
            "id": id,
            "indice": indice,
        })
    }

    pub(super) fn emitir_itens(&mut self) {
        let modo = if self.d.modo_fila {
            "fila"
        } else if self.d.modo_inscricoes {
            "inscricoes"
        } else if self.d.modo_secoes {
            "secoes"
        } else if self.d.resultado_tipo == "playlists" {
            "playlists"
        } else if self.d.resultado_tipo == "canais" {
            "canais"
        } else if self.d.modo_historico {
            "historico"
        } else {
            "videos"
        };
        if self.modo_conteudo != QString::from(modo) {
            self.modo_conteudo = QString::from(modo);
            self.modo_conteudo_changed();
        }

        let posicoes = biblioteca::posicoes_videos();
        let itens: Vec<Value> = match modo {
            "fila" => self
                .d
                .fila_manual
                .iter()
                .enumerate()
                .map(|(indice, video)| {
                    let mut item = self.video_item(video, indice, None, false, &posicoes);
                    let total = self.d.fila_manual.len();
                    item["tipo"] = json!("fila");
                    item["removivel"] = json!(true);
                    item["numero"] = json!(indice + 1);
                    item["primeiro"] = json!(indice == 0);
                    item["ultimo"] = json!(indice + 1 >= total);
                    item
                })
                .collect(),
            "inscricoes" => self
                .d
                .inscricoes_lista
                .iter()
                .enumerate()
                .map(|(indice, ins)| self.inscricao_item(ins, indice))
                .collect(),
            "secoes" => self
                .d
                .secoes_lista
                .iter()
                .enumerate()
                .map(|(indice, secao)| self.secao_item(secao, indice))
                .collect(),
            "playlists" => self
                .d
                .playlists_resultados
                .iter()
                .enumerate()
                .map(|(indice, pl)| self.playlist_item(pl, indice))
                .collect(),
            "canais" => self
                .d
                .canais_resultados
                .iter()
                .enumerate()
                .map(|(indice, canal)| self.canal_item(canal, indice))
                .collect(),
            "historico" => {
                let filtro = self.d.historico_filtro.trim().to_lowercase();
                self.d
                    .videos
                    .iter()
                    .filter(|video| {
                        filtro.is_empty()
                            || video.titulo.to_lowercase().contains(&filtro)
                            || video
                                .canal
                                .as_deref()
                                .is_some_and(|canal| canal.to_lowercase().contains(&filtro))
                    })
                    .enumerate()
                    .map(|(indice, video)| self.video_item(video, indice, None, true, &posicoes))
                    .collect()
            }
            _ => self
                .d
                .videos
                .iter()
                .enumerate()
                .map(|(indice, video)| self.video_item(video, indice, None, false, &posicoes))
                .collect(),
        };

        let texto =
            serde_json::to_string(&Value::Array(itens)).unwrap_or_else(|_| "[]".to_string());
        let novo = QString::from(texto.as_str());
        if self.itens_json != novo {
            self.itens_json = novo;
            self.itens_json_changed();
        }
        self.emitir_lateral();
        self.emitir_filtros();
    }

    pub(super) fn emitir_filtros(&mut self) {
        let mut categorias = vec!["Todas as categorias".to_string()];
        for c in &self.d.categorias {
            categorias.push(c.titulo.clone());
        }
        let categoria_indice = self
            .d
            .categoria
            .as_ref()
            .and_then(|id| self.d.categorias_ids.iter().position(|x| x == id))
            .map(|i| i as i64 + 1)
            .unwrap_or(0);

        let ordens = ["Relevância", "Data", "Visualizações", "Avaliação"];
        let ordem_indice = match self.d.ordem_busca.as_str() {
            "date" => 1,
            "viewCount" => 2,
            "rating" => 3,
            _ => 0,
        };
        let duracoes = [
            "Qualquer duração",
            "Curta (<4 min)",
            "Média (4-20)",
            "Longa (>20)",
        ];
        let duracao_indice = match self.d.duracao_busca.as_str() {
            "short" => 1,
            "medium" => 2,
            "long" => 3,
            _ => 0,
        };
        let definicoes = ["Qualquer definição", "HD", "Somente SD"];
        let definicao_indice = match self.d.definicao_busca.as_str() {
            "high" => 1,
            "standard" => 2,
            _ => 0,
        };
        let tipos = ["Vídeos", "Canais", "Playlists"];
        let tipo_indice = match self.d.tipo_busca.as_str() {
            "channel" => 1,
            "playlist" => 2,
            _ => 0,
        };
        let periodos = [
            "Qualquer data",
            "Última hora",
            "Últimas 24 h",
            "Últimos 7 dias",
            "Últimos 30 dias",
        ];
        let periodo_indice = match self.d.periodo_busca.as_str() {
            "hour" => 1,
            "day" => 2,
            "week" => 3,
            "month" => 4,
            _ => 0,
        };
        let mut ativos = 0;
        if ordem_indice != 0 {
            ativos += 1;
        }
        if duracao_indice != 0 {
            ativos += 1;
        }
        if self.d.ao_vivo_busca {
            ativos += 1;
        }
        if definicao_indice != 0 {
            ativos += 1;
        }
        if self.d.legenda_busca {
            ativos += 1;
        }
        if self.d.incorporavel_busca {
            ativos += 1;
        }
        if tipo_indice != 0 {
            ativos += 1;
        }
        if periodo_indice != 0 {
            ativos += 1;
        }
        if categoria_indice != 0 {
            ativos += 1;
        }
        let contexto = if self.modo_player {
            "oculto"
        } else if self.d.modo_fila
            || self.d.modo_historico
            || self.d.modo_inscricoes
            || self.d.modo_secoes
            || self.d.modo_playlists_canal
        {
            "outro"
        } else {
            match &self.d.consulta {
                Consulta::Busca(_) | Consulta::BuscaCanais(_) | Consulta::BuscaPlaylists(_) => {
                    "busca"
                }
                Consulta::Tendencias => "tendencias",
                _ => "outro",
            }
        };
        let valor = json!({
            "contexto": contexto,
            "categorias": categorias,
            "categoria_indice": categoria_indice,
            "ordens": ordens,
            "ordem_indice": ordem_indice,
            "duracoes": duracoes,
            "duracao_indice": duracao_indice,
            "ao_vivo": self.d.ao_vivo_busca,
            "definicoes": definicoes,
            "definicao_indice": definicao_indice,
            "legenda": self.d.legenda_busca,
            "incorporavel": self.d.incorporavel_busca,
            "tipos": tipos,
            "tipo_indice": tipo_indice,
            "periodos": periodos,
            "periodo_indice": periodo_indice,
            "ativos": ativos,
        });
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.filtros_json != novo {
            self.filtros_json = novo;
            self.filtros_json_changed();
        }
    }

    pub(super) fn emitir_canal(&mut self) {
        let (id, titulo, detalhe, descricao) = match &self.d.canal_info {
            Some(canal) => {
                let descricao = canal
                    .descricao
                    .as_deref()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .unwrap_or("Sem descrição pública.")
                    .to_string();
                (
                    canal.id.clone(),
                    canal.titulo.clone(),
                    formato::inscritos(canal.inscritos),
                    descricao,
                )
            }
            None => (
                self.d.canal_atual.clone().unwrap_or_default(),
                "Canal".to_string(),
                String::new(),
                String::new(),
            ),
        };
        let inscrito = !id.is_empty() && biblioteca::esta_inscrito(&id);
        let avatar = youtube::caminho_miniatura(&format!("avatar-{id}"));
        let valor = json!({
            "visivel": self.d.canal_visivel,
            "id": id,
            "titulo": titulo,
            "detalhe": detalhe,
            "descricao": descricao,
            "inscrito": inscrito,
            "botao_inscrever": if inscrito { "Inscrito (remover)" } else { "Inscrever" },
            "avatar_inicial": inicial(&titulo),
            "avatar_caminho": caminho_para_url(&avatar),
        });
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.canal_json != novo {
            self.canal_json = novo;
            self.canal_json_changed();
        }
    }

    pub(super) fn emitir_player(&mut self) {
        let qualidades = [
            "Auto", "720p", "480p", "360p", "1080p", "1440p", "2160p", "Melhor",
        ];
        let velocidades: Vec<&str> = VELOCIDADES.iter().map(|(_, r)| *r).collect();
        let velocidades_valores: Vec<f64> = VELOCIDADES.iter().map(|(v, _)| *v).collect();
        let tempo_tooltip = self
            .d
            .capitulo_ativo
            .and_then(|i| self.d.capitulos.get(i))
            .map(|(_, titulo)| titulo.clone())
            .unwrap_or_default();
        let valor = json!({
            "visivel": self.modo_player,
            "pausado": self.d.pausado,
            "ocioso": self.d.video_ocioso,
            "carregando": self.d.carregando_video,
            "tempo": self.d.tempo_texto,
            "tempo_tooltip": tempo_tooltip,
            "posicao": self.d.posicao,
            "duracao": self.d.duracao.unwrap_or(0.0),
            "volume": self.d.volume_atual,
            "mudo": self.d.volume_atual <= 0.5,
            "autoplay": self.d.autoplay_ativo,
            "qualidade_indice": indice_qualidade(&self.d.qualidade),
            "qualidades": qualidades,
            "velocidade_indice": indice_velocidade(self.d.velocidade),
            "velocidades": velocidades,
            "velocidades_valores": velocidades_valores,
            "pulo": self.d.pulo_segundos,
            "pulos": [5, 10, 15, 30],
            "repetir": self.d.repetir,
            "sponsorblock": self.d.sponsorblock_ativo,
            "legendas": self.d.legendas_ativo,
            "legenda_idioma": self.d.legenda_idioma.clone().unwrap_or_default(),
            "video_recolhido": self.video_recolhido,
            "tela_cheia": self.tela_cheia,
            "embed_ativo": self.d.video_embutido.is_some(),
            "tem_video": self.d.video_atual.is_some(),
        });
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.player_json != novo {
            self.player_json = novo;
            self.player_json_changed();
        }
        self.sincronizar_video_visivel();
    }

    pub(super) fn emitir_detalhes(&mut self) {
        let limite = 280usize;
        let chars: Vec<char> = self.d.descricao_completa.chars().collect();
        let longa = chars.len() > limite;
        let descricao = if !self.d.descricao_expandida && longa {
            let mut s: String = chars.into_iter().take(limite).collect();
            s.push('…');
            s
        } else {
            self.d.descricao_completa.clone()
        };
        let capitulos: Vec<Value> = self
            .d
            .capitulos
            .iter()
            .enumerate()
            .map(|(i, (segundos, titulo))| {
                let tempo = formato::duracao(Some(*segundos as u64));
                json!({
                    "segundos": segundos,
                    "tempo": tempo,
                    "titulo": titulo,
                    "rotulo": format!("{tempo}  {titulo}"),
                    "ativo": self.d.capitulo_ativo == Some(i),
                })
            })
            .collect();
        let valor = json!({
            "titulo": self.d.painel_titulo,
            "meta": self.d.painel_meta,
            "curtidas": self.d.painel_curtidas,
            "curtidas_visivel": !self.d.painel_curtidas.is_empty(),
            "descricao": descricao,
            "descricao_longa": longa,
            "descricao_expandida": self.d.descricao_expandida,
            "descricao_botao": if self.d.descricao_expandida { "Mostrar menos" } else { "Mostrar mais" },
            "capitulos_visivel": !self.d.capitulos.is_empty(),
            "capitulos": capitulos,
        });
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.detalhes_json != novo {
            self.detalhes_json = novo;
            self.detalhes_json_changed();
        }
    }

    fn serializar_comentario(
        &self,
        c: &youtube::ComentarioVideo,
        permitir_respostas: bool,
    ) -> Value {
        let id = c.id.clone().unwrap_or_default();
        let mut meta_parts = Vec::new();
        if let Some(publicado) = c.publicado_em.as_deref().and_then(formato::tempo_relativo) {
            meta_parts.push(publicado);
        }
        if let Some(cur) = c.curtidas {
            if cur > 0 {
                meta_parts.push(format!("👍 {cur}"));
            }
        }
        if permitir_respostas {
            if let Some(resp) = c.respostas {
                if resp > 0 {
                    meta_parts.push(format!(
                        "{resp} {}",
                        if resp == 1 { "resposta" } else { "respostas" }
                    ));
                }
            }
        }

        let mut respostas_texto = String::new();
        let mut respostas_visivel = false;
        let mut respostas_sensivel = true;
        let mut respostas_aberto = false;
        let mut respostas_itens: Vec<Value> = Vec::new();

        if permitir_respostas && !id.is_empty() && c.respostas.unwrap_or(0) > 0 {
            if let Some(estado) = self.d.respostas_comentarios.get(&id) {
                respostas_texto = estado.rotulo.clone();
                respostas_visivel = estado.visivel;
                respostas_sensivel = estado.sensivel;
                respostas_aberto = estado.aberto;
                for filha in &estado.itens {
                    respostas_itens.push(self.serializar_comentario(filha, false));
                }
            } else {
                let qtd = c.respostas.unwrap_or(0);
                respostas_texto = format!(
                    "Ver {} {}",
                    qtd,
                    if qtd == 1 { "resposta" } else { "respostas" }
                );
                respostas_visivel = true;
                respostas_sensivel = true;
            }
        }

        json!({
            "id": id,
            "autor": c.autor,
            "texto": c.texto,
            "meta": meta_parts.join(" · "),
            "curtidas": c.curtidas.unwrap_or(0),
            "respostas": c.respostas.unwrap_or(0),
            "respostas_texto": respostas_texto,
            "respostas_botao": respostas_visivel && !respostas_texto.is_empty(),
            "respostas_visivel": respostas_visivel,
            "respostas_sensivel": respostas_sensivel,
            "respostas_aberto": respostas_aberto,
            "respostas_itens": respostas_itens,
        })
    }

    pub(super) fn emitir_comentarios(&mut self) {
        let itens: Vec<Value> = self
            .d
            .comentarios
            .iter()
            .map(|c| self.serializar_comentario(c, true))
            .collect();
        let valor = json!({
            "status": self.d.comentarios_status,
            "status_visivel": self.d.comentarios_status_visivel,
            "ordem": self.d.comentarios_ordem,
            "mais_visivel": self.d.comentarios_mais_visivel,
            "mais_sensivel": self.d.comentarios_mais_sensivel,
            "itens": itens,
        });
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.comentarios_json != novo {
            self.comentarios_json = novo;
            self.comentarios_json_changed();
        }
    }

    pub(super) fn emitir_lateral(&mut self) {
        let valor = if !self.modo_player {
            json!({ "titulo": "", "itens": [] })
        } else {
            let titulo = match &self.d.consulta {
                Consulta::Busca(_) | Consulta::BuscaCanais(_) | Consulta::BuscaPlaylists(_) => {
                    "Resultados"
                }
                Consulta::Tendencias => "A seguir",
                Consulta::CanalUploads(_) | Consulta::CanalPopulares(_) => "Canal",
                Consulta::Playlist(_) => "Playlist",
            };
            let posicoes = biblioteca::posicoes_videos();
            let mut itens = Vec::new();
            for video in &self.d.videos {
                if self.d.video_atual.as_deref() == Some(video.id.as_str()) {
                    continue;
                }
                let indice = itens.len();
                itens.push(self.video_item(video, indice, None, false, &posicoes));
                if itens.len() >= 30 {
                    break;
                }
            }
            json!({ "titulo": titulo, "itens": itens })
        };
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.lateral_json != novo {
            self.lateral_json = novo;
            self.lateral_json_changed();
        }
    }

    pub(super) fn emitir_sugestoes(&mut self) {
        let termo = self.texto_busca.to_string();
        let termo_limpo = termo.trim().to_string();
        let mut itens = Vec::new();
        for (indice, item) in self.d.sugestoes.iter().enumerate() {
            let (texto, remota) = match item {
                Sugestao::Recente(t) => (t.clone(), false),
                Sugestao::Remota(t) => (t.clone(), true),
            };
            let cabecalho = match item {
                Sugestao::Recente(_) if indice == 0 => "Buscas recentes",
                Sugestao::Remota(_)
                    if indice == 0
                        || matches!(
                            self.d.sugestoes.get(indice - 1),
                            Some(Sugestao::Recente(_))
                        ) =>
                {
                    "Sugestões"
                }
                _ => "",
            };
            let texto_html = if termo_limpo.is_empty() {
                texto
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
                    .replace('"', "&quot;")
            } else {
                realcar_html(&texto, &termo_limpo)
            };
            itens.push(json!({
                "texto": texto,
                "texto_html": texto_html,
                "remota": remota,
                "cabecalho": cabecalho,
                "indice": indice,
            }));
        }
        let texto = Value::Array(itens).to_string();
        let novo = QString::from(texto.as_str());
        if self.sugestoes_json != novo {
            self.sugestoes_json = novo;
            self.sugestoes_json_changed();
        }
    }

    pub(super) fn emitir_dialogo(&mut self) {
        let aberto = self.dialogo_aberto.to_string();
        let valor = match aberto.as_str() {
            "config" => {
                let regioes: Vec<Value> = self
                    .d
                    .config_regioes
                    .iter()
                    .map(|item| {
                        let rotulo = if item.nome == item.codigo {
                            item.codigo.clone()
                        } else {
                            format!("{} ({})", item.nome, item.codigo)
                        };
                        json!({ "codigo": item.codigo, "rotulo": rotulo })
                    })
                    .collect();
                let idiomas: Vec<Value> = self
                    .d
                    .config_idiomas
                    .iter()
                    .map(|item| {
                        let rotulo = if item.nome == item.codigo {
                            item.codigo.clone()
                        } else {
                            format!("{} ({})", item.nome, item.codigo)
                        };
                        json!({ "codigo": item.codigo, "rotulo": rotulo })
                    })
                    .collect();
                let regiao_indice = indice_item_i18n(&self.d.config_regioes, &self.d.regiao);
                let idioma_indice = indice_item_i18n(&self.d.config_idiomas, &self.d.idioma);
                json!({
                    "regioes": regioes,
                    "regiao_indice": regiao_indice,
                    "idiomas": idiomas,
                    "idioma_indice": idioma_indice,
                    "carregando": self.d.config_carregando,
                    "status": self.d.config_status,
                    "regiao_atual": self.d.regiao,
                    "idioma_atual": self.d.idioma,
                })
            }
            "inscricoes" => {
                let itens: Vec<Value> = self
                    .d
                    .inscricoes_dialogo
                    .iter()
                    .map(|ins| json!({ "id": ins.id, "nome": ins.nome, "feed": ins.feed }))
                    .collect();
                json!({
                    "itens": itens,
                    "status": self.d.inscricoes_status,
                    "status_erro": self.d.inscricoes_status_erro,
                    "input_seq": self.d.inscricoes_input_seq,
                })
            }
            "retomar" => match &self.d.retomar_pendente {
                Some(p) => json!({
                    "titulo": p.titulo,
                    "texto": format!(
                        "Você parou em {}. Deseja continuar de onde parou ou começar do início?",
                        formato::duracao(Some(p.segundos))
                    ),
                    "continuar_rotulo": format!(
                        "Continuar de {}",
                        formato::duracao(Some(p.segundos))
                    ),
                }),
                None => json!({ "titulo": "", "texto": "", "continuar_rotulo": "Continuar" }),
            },
            "usoApi" => {
                let configurada = youtube::configurada();
                let uso = youtube::uso_api();
                let estado = if configurada {
                    "Chave da API configurada — dados públicos, sem OAuth."
                } else {
                    "Chave da API não configurada — a busca usa o yt-dlp como alternativa."
                };
                let linhas = vec![
                    json!({
                        "titulo": "Buscas (search.list)",
                        "valor": format!("{} de 100 buscas/dia (bucket próprio do search.list)", uso.buscas),
                    }),
                    json!({
                        "titulo": "Detalhes de vídeos (videos.list)",
                        "valor": format!("{} chamada(s) a videos.list nesta sessão", uso.detalhes_videos),
                    }),
                    json!({
                        "titulo": "Outras listagens",
                        "valor": format!("{} outras listagens nesta sessão", uso.listagens),
                    }),
                ];
                json!({
                    "configurada": configurada,
                    "estado": estado,
                    "linhas": linhas,
                    "notas": "Os contadores são estimados apenas desta sessão. Se a API falhar ou a cota acabar, a busca recorre ao yt-dlp.",
                })
            }
            "atualizar" => json!({
                "titulo": "Como atualizar",
                "dica": "O RustTube é distribuído pelo código-fonte. Para atualizar, execute os passos abaixo no diretório do repositório.",
                "passos": [
                    { "titulo": "1. Atualize o código", "valor": "git pull" },
                    { "titulo": "2. Recompile", "valor": "cargo build --release" },
                    {
                        "titulo": "3. Reinicie o app",
                        "valor": "Feche o RustTube e abra novamente:\n./target/release/rusttube interface"
                    }
                ],
                "nota": "No terminal, `rusttube atualizar` mostra estas mesmas instruções. Alterações locais não commitadas podem precisar de `git stash` antes do `git pull`.",
            }),
            "diagnostico" => json!({
                "texto": self.d.diagnostico_texto,
                "carregando": self.d.diagnostico_carregando,
                "status": if self.d.diagnostico_copiado { "Relatório copiado." } else { "" },
            }),
            "download" => json!({
                "url": self.d.download_url,
                "titulo": self.d.download_titulo,
                "destino": self.d.download_destino,
                "modo": self.d.download_modo,
                "qualidade": self.d.download_qualidade,
                "status": self.d.download_status,
                "progresso": self.d.download_progresso,
                "em_andamento": self.d.download_em_andamento,
                "concluido": self.d.download_concluido,
            }),
            "sobre" => json!({
                "nome": "RustTube",
                "versao": env!("CARGO_PKG_VERSION"),
                "comentarios": "Player de YouTube leve para Linux",
                "desenvolvedores": "Gabriel",
                "desenvolvedor": "RustTube contributors",
                "copyright": "© 2026 RustTube contributors",
                "site": "https://github.com/usergabrielXXX/RustTube",
                "issues": "https://github.com/usergabrielXXX/RustTube/issues",
                "licenca": "MIT",
            }),
            "legendas" => {
                let automatico = self.d.legenda_idioma.is_none();
                let mut faixas = vec![json!({
                    "codigo": "",
                    "rotulo": "Automático (preferir português)",
                    "detalhe": "Português manual, depois automático, depois inglês",
                    "selecionado": automatico,
                })];
                for legenda in &self.d.legendas_faixas {
                    let tipo = if legenda.automatica {
                        "automática"
                    } else {
                        "manual"
                    };
                    faixas.push(json!({
                        "codigo": legenda.codigo,
                        "rotulo": legenda.rotulo(),
                        "detalhe": format!("Faixa {tipo} • código {}", legenda.codigo),
                        "selecionado": self.d.legenda_idioma.as_deref() == Some(legenda.codigo.as_str()),
                    }));
                }
                json!({
                    "faixas": faixas,
                    "automatico": automatico,
                    "automatico_rotulo": "Automático (preferir português)",
                    "automatico_detalhe": "Português manual, depois automático, depois inglês",
                    "automatico_selecionado": automatico,
                })
            }
            "limparHistorico" => json!({
                "titulo": "Limpar histórico?",
                "texto": "Todos os vídeos e posições salvas serão removidos.",
            }),
            "atalhos" => json!({
                "secoes": [
                    {
                        "titulo": "Reprodução",
                        "grupos": [
                            {
                                "titulo": "Player",
                                "atalhos": [
                                    { "tecla": "Espaço", "descricao": "Pausar ou continuar" },
                                    { "tecla": "J", "descricao": "Voltar 10 s" },
                                    { "tecla": "L", "descricao": "Avançar 10 s" },
                                    { "tecla": "M", "descricao": "Ativar ou desativar mudo" },
                                    { "tecla": "↑", "descricao": "Aumentar volume" },
                                    { "tecla": "↓", "descricao": "Diminuir volume" },
                                    { "tecla": "F11", "descricao": "Tela cheia" },
                                    { "tecla": "Esc", "descricao": "Sair da tela cheia" }
                                ]
                            }
                        ]
                    },
                    {
                        "titulo": "Busca",
                        "grupos": [
                            {
                                "titulo": "Campo de busca",
                                "atalhos": [
                                    { "tecla": "Enter", "descricao": "Pesquisar" },
                                    { "tecla": "↓", "descricao": "Escolher sugestão" },
                                    { "tecla": "Esc", "descricao": "Fechar sugestões" }
                                ]
                            }
                        ]
                    }
                ]
            }),
            _ => json!({}),
        };
        let texto = valor.to_string();
        let novo = QString::from(texto.as_str());
        if self.dialogo_json != novo {
            self.dialogo_json = novo;
            self.dialogo_json_changed();
        }
    }

    pub(super) fn abrir_dialogo(&mut self, id: &str) {
        let novo = QString::from(id);
        if self.dialogo_aberto != novo {
            self.dialogo_aberto = novo;
            self.dialogo_aberto_changed();
        }
        self.ajustar_video_embutido();
        self.emitir_dialogo();
    }

    pub(super) fn fechar_dialogo_impl(&mut self) {
        let novo = QString::from("");
        if self.dialogo_aberto != novo {
            self.dialogo_aberto = novo;
            self.dialogo_aberto_changed();
        }
        self.d.retomar_pendente = None;
        self.ajustar_video_embutido();
        self.emitir_dialogo();
    }

    #[allow(dead_code)]
    pub(super) fn limpar_grade_impl(&mut self) {
        self.d.modo_inscricoes = false;
        self.d.modo_fila = false;
        self.d.modo_secoes = false;
        self.emitir_itens();
    }
}

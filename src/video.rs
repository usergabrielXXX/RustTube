// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

/// Dados de um vídeo que bastam para listar resultados e tocar depois.
///
/// É o tipo comum das duas fontes de dados (`youtube` e `ytdlp`), para a
/// interface não precisar saber de onde o vídeo veio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoResumo {
    pub id: String,
    pub titulo: String,
    pub canal: Option<String>,
    pub canal_id: Option<String>,
    pub duracao_segundos: Option<u64>,
    pub visualizacoes: Option<u64>,
    /// Data de publicação em RFC 3339 (`2026-12-10T18:19:00Z`), quando houver.
    pub publicado_em: Option<String>,
    pub ao_vivo: bool,
    pub url: String,
    pub miniatura: Option<String>,
    pub descricao: Option<String>,
    pub curtidas: Option<u64>,
    pub contagem_comentarios: Option<u64>,
    /// `contentDetails.caption`: o vídeo tem faixa de legenda disponível.
    pub legendas: bool,
    /// `contentDetails.definition`: o vídeo está em HD.
    pub hd: bool,
    /// `status.embeddable`: `Some(false)` indica vídeo não incorporável.
    pub incorporavel: Option<bool>,
    /// `liveStreamingDetails.concurrentViewers` em transmissões ao vivo.
    pub espectadores_ao_vivo: Option<u64>,
    /// Resumo legível de `contentDetails.regionRestriction`.
    pub restricao_regional: Option<String>,
    /// Idioma do áudio/título (`snippet.defaultAudioLanguage`/`defaultLanguage`).
    pub idioma: Option<String>,
    /// Licença do vídeo (`status.license`).
    pub licenca: Option<String>,
    /// Categoria (`snippet.categoryId`).
    pub categoria_id: Option<String>,
    /// Conteúdo alterado/sintético declarado (`status.containsSyntheticMedia`).
    pub conteudo_sintetico: Option<bool>,
}

impl VideoResumo {
    /// Monta a URL canônica a partir do identificador do YouTube.
    pub fn url_do_id(id: &str) -> String {
        format!("https://www.youtube.com/watch?v={id}")
    }
}

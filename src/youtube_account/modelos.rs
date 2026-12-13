// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

/// Informações básicas da conta/canal autenticado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContaInfo {
    pub id_canal: String,
    pub titulo: String,
    pub handle: Option<String>,
    pub url_avatar: Option<String>,
}

/// Inscrição do usuário em um canal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inscricao {
    pub id_inscricao: String,
    pub id_canal: String,
    pub titulo_canal: String,
    pub descricao: Option<String>,
    pub url_avatar: Option<String>,
}

/// Página paginada de inscrições.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaginaInscricoes {
    pub itens: Vec<Inscricao>,
    pub proxima_pagina: Option<String>,
}

/// Comentário de vídeo (top-level ou resposta).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comentario {
    pub id: String,
    pub autor: String,
    pub texto: String,
    pub publicado_em: Option<String>,
    pub id_pai: Option<String>,
}

/// Página paginada de comentários.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaginaComentarios {
    pub itens: Vec<Comentario>,
    pub proxima_pagina: Option<String>,
}

/// Avaliação aplicável a um vídeo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvaliacaoVideo {
    Gostei,
    Nenhuma,
}

/// Estado local da sessão (sem segredos).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoSessao {
    Desconectado,
    Autorizando,
    Conectado(ContaInfo),
    Erro(String),
    Expirada,
}

impl EstadoSessao {
    /// Indica se há uma conta conectada.
    pub fn esta_conectado(&self) -> bool {
        matches!(self, Self::Conectado(_))
    }
}

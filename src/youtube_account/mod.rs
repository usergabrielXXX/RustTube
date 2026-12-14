// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

//! Integração opcional com conta Google/YouTube.
//!
//! O módulo é isolado do restante do app: a UI chama operações de alto nível
//! e nunca manipula tokens, códigos OAuth ou cabeçalhos de autorização.

pub mod api;
pub mod auth;
pub mod erro;
pub mod modelos;

pub use erro::ErroConta;
pub use modelos::{AvaliacaoVideo, Comentario, ContaInfo, PaginaComentarios, PaginaInscricoes};

use std::sync::{Mutex, OnceLock};

fn trava_sessao() -> &'static Mutex<()> {
    static TRAVA: OnceLock<Mutex<()>> = OnceLock::new();
    TRAVA.get_or_init(|| Mutex::new(()))
}

/// Escopo mínimo para leitura da conta/inscrições.
pub const ESCOPO_LEITURA: &str = "https://www.googleapis.com/auth/youtube.readonly";
/// Escopo para gerenciar inscrições/avaliações/comentários (inclui leitura).
pub const ESCOPO_GERENCIAMENTO: &str = "https://www.googleapis.com/auth/youtube.force-ssl";

/// Fachada de operações de conta.
///
/// Login é opcional; todas as operações que exigem conta retornam erro claro
/// quando não autenticado.
#[derive(Debug, Default, Clone)]
pub struct ContaYoutube;

impl ContaYoutube {
    /// Cria a fachada do módulo.
    pub fn novo() -> Self {
        Self
    }

    /// Valida a configuração OAuth antes de abrir o navegador.
    ///
    /// Permite à interface avisar sobre credenciais ausentes sem exibir o
    /// toast de "abrindo navegador" e sem iniciar uma thread inútil.
    pub fn verificar_configuracao(&self, escopos: Vec<String>) -> Result<(), ErroConta> {
        auth::oauth::ConfigOAuth::carregar(escopos).map(|_| ())
    }

    /// Inicia o fluxo de login (OAuth 2.0 + PKCE) e persiste a sessão no keyring.
    pub fn entrar(&self, escopos: Vec<String>) -> Result<(), ErroConta> {
        let config = auth::oauth::ConfigOAuth::carregar(escopos)?;
        let autorizacao = auth::oauth::entrar(&config)?;
        let sessao = auth::armazenamento_tokens::Sessao::de_tokens(autorizacao.tokens);
        auth::armazenamento_tokens::salvar(&sessao)?;
        Ok(())
    }

    /// Encerra a sessão local e remove tokens armazenados.
    ///
    /// Não revoga a autorização no Google (revogação remota é opcional).
    pub fn sair(&self) -> Result<(), ErroConta> {
        auth::armazenamento_tokens::remover()
    }

    /// Devolve a sessão local, renovando access token se expirado.
    pub fn sessao_valida(&self) -> Result<Option<auth::armazenamento_tokens::Sessao>, ErroConta> {
        let _guarda = trava_sessao().lock().unwrap_or_else(|e| e.into_inner());

        let Some(mut sessao) = auth::armazenamento_tokens::carregar()? else {
            return Ok(None);
        };
        if !sessao.expirada() {
            return Ok(Some(sessao));
        }
        let Some(refresh_token) = sessao.refresh_token.clone() else {
            let _ = auth::armazenamento_tokens::remover();
            return Err(ErroConta::SessaoExpirada);
        };
        // Para refresh só precisamos do client_id; escopos não são reenviados.
        let config = auth::oauth::ConfigOAuth::carregar(sessao.escopos.clone())?;
        match auth::oauth::renovar_access_token(&config, &refresh_token) {
            Ok(tokens) => {
                sessao.atualizar_com_refresh(tokens);
                auth::armazenamento_tokens::salvar(&sessao)?;
                Ok(Some(sessao))
            }
            Err(ErroConta::SessaoExpirada) => {
                let _ = auth::armazenamento_tokens::remover();
                Err(ErroConta::SessaoExpirada)
            }
            Err(e) => Err(e),
        }
    }

    /// Devolve a conta conectada, se houver sessão válida/restaurável.
    /// Devolve a conta conectada, se houver sessão válida/restaurável.
    pub fn conta_atual(&self) -> Result<Option<ContaInfo>, ErroConta> {
        let Some(sessao) = self.sessao_valida()? else {
            return Ok(None);
        };
        api::operacoes::meu_canal(&sessao).map(Some)
    }

    fn exigir_sessao(&self) -> Result<auth::armazenamento_tokens::Sessao, ErroConta> {
        self.sessao_valida()?.ok_or(ErroConta::NaoAutenticado)
    }

    /// Lista inscrições do usuário autenticado.
    pub fn listar_inscricoes(&self, pagina: Option<&str>) -> Result<PaginaInscricoes, ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::listar_inscricoes(&sessao, pagina)
    }

    /// Inscreve-se em um canal pelo ID.
    pub fn inscrever(&self, id_canal: &str) -> Result<(), ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::inscrever(&sessao, id_canal)
    }

    /// Cancela uma inscrição pelo ID da inscrição.
    pub fn cancelar_inscricao(&self, id_inscricao: &str) -> Result<(), ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::cancelar_inscricao(&sessao, id_inscricao)
    }

    /// Avalia um vídeo (gostei / remover avaliação).
    pub fn avaliar_video(
        &self,
        id_video: &str,
        avaliacao: AvaliacaoVideo,
    ) -> Result<(), ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::avaliar_video(&sessao, id_video, avaliacao)
    }

    /// Lista comentários de um vídeo.
    pub fn listar_comentarios(
        &self,
        id_video: &str,
        pagina: Option<&str>,
    ) -> Result<PaginaComentarios, ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::listar_comentarios(&sessao, id_video, pagina)
    }

    /// Publica um comentário no vídeo.
    pub fn comentar(&self, id_video: &str, texto: &str) -> Result<Comentario, ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::comentar(&sessao, id_video, texto)
    }

    /// Responde a um comentário existente.
    pub fn responder_comentario(
        &self,
        id_comentario_pai: &str,
        texto: &str,
    ) -> Result<Comentario, ErroConta> {
        let sessao = self.exigir_sessao()?;
        api::operacoes::responder_comentario(&sessao, id_comentario_pai, texto)
    }
}

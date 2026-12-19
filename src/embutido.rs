// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

#![allow(dead_code)]
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;

use cpp::cpp;
use qmetaobject::QString;

type Display = c_void;
type XErrorHandler = unsafe extern "C" fn(*mut Display, *mut c_void) -> i32;

#[link(name = "X11")]
extern "C" {
    fn XOpenDisplay(name: *const i8) -> *mut Display;
    fn XCloseDisplay(display: *mut Display) -> i32;
    fn XCreateSimpleWindow(
        display: *mut Display,
        parent: u64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        border_width: u32,
        border: u64,
        background: u64,
    ) -> u64;
    fn XDestroyWindow(display: *mut Display, window: u64) -> i32;
    fn XMapWindow(display: *mut Display, window: u64) -> i32;
    fn XUnmapWindow(display: *mut Display, window: u64) -> i32;
    fn XMoveResizeWindow(
        display: *mut Display,
        window: u64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> i32;
    fn XFlush(display: *mut Display) -> i32;
    fn XSync(display: *mut Display, discard: i32) -> i32;
    fn XRaiseWindow(display: *mut Display, window: u64) -> i32;
    fn XSetWindowBackground(display: *mut Display, window: u64, pixel: u64) -> i32;
    fn XClearWindow(display: *mut Display, window: u64) -> i32;
    fn XGetGeometry(
        display: *mut Display,
        drawable: u64,
        root: *mut u64,
        x: *mut i32,
        y: *mut i32,
        width: *mut u32,
        height: *mut u32,
        border_width: *mut u32,
        depth: *mut u32,
    ) -> i32;
    fn XSetErrorHandler(handler: XErrorHandler) -> XErrorHandler;
}

unsafe extern "C" fn ignorar_erro_x11(_display: *mut Display, _evento: *mut c_void) -> i32 {
    0
}

static PLATAFORMA_QT: OnceLock<Option<String>> = OnceLock::new();

/// Nome da plataforma Qt em uso (ex.: `xcb`, `wayland`), ou `None` quando não
/// há `QGuiApplication` viva (ex.: comando `diagnostico` sem interface).
///
/// O primeiro valor é capturado na thread principal ao criar o `QmlEngine` e
/// reutilizado nas consultas seguintes, inclusive de threads de fundo.
pub fn plataforma_qt() -> Option<String> {
    PLATAFORMA_QT
        .get_or_init(|| unsafe {
            let nome = cpp!([] -> QString as "QString" {
                if (!qobject_cast<QGuiApplication *>(QCoreApplication::instance()))
                    return QString();
                return QGuiApplication::platformName();
            });
            let nome = nome.to_string();
            let nome = nome.trim();
            if nome.is_empty() {
                None
            } else {
                Some(nome.to_string())
            }
        })
        .clone()
}

/// Backend gráfico efetivo usado pelo app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendGrafico {
    /// Sessão X11 com Qt no plugin `xcb` (embed por janela filha X11).
    X11,
    /// Sessão Wayland com Qt no `xcb` via XWayland (embed X11 continua válido).
    XWayland,
    /// Wayland nativo com Qt no plugin `wayland` (sem embed; janela externa).
    Wayland,
    /// Outro plugin Qt sem classificação específica (ex.: `offscreen`).
    Outro(String),
}

impl BackendGrafico {
    /// Descrição legível para diagnóstico e logs.
    pub fn rotulo(&self) -> String {
        match self {
            BackendGrafico::X11 => "X11 (Qt xcb)".to_string(),
            BackendGrafico::XWayland => "XWayland (Qt xcb sobre sessão Wayland)".to_string(),
            BackendGrafico::Wayland => "Wayland nativo (Qt wayland)".to_string(),
            BackendGrafico::Outro(nome) => format!("outro ({nome})"),
        }
    }

    /// Como o player é exibido neste backend.
    pub fn modo_embed(&self) -> &'static str {
        match self {
            BackendGrafico::X11 | BackendGrafico::XWayland => "embutido via X11 (--wid)",
            BackendGrafico::Wayland | BackendGrafico::Outro(_) => {
                "janela externa do mpv (sem embed neste backend)"
            }
        }
    }
}

/// Classifica o backend gráfico a partir da plataforma Qt e do ambiente.
///
/// `plataforma_qt` é o nome retornado por `QGuiApplication::platformName()`
/// (`None` quando não há GUI); `sessao` é `XDG_SESSION_TYPE`; os demais
/// indicam presença de `WAYLAND_DISPLAY`/`DISPLAY`. Função pura para testes.
pub fn classificar_backend(
    plataforma_qt: Option<&str>,
    sessao: Option<&str>,
    tem_wayland_display: bool,
    tem_display: bool,
) -> BackendGrafico {
    let sessao_wayland = sessao
        .map(|s| s.trim().eq_ignore_ascii_case("wayland"))
        .unwrap_or(false);
    let plataforma = plataforma_qt.map(str::trim).filter(|p| !p.is_empty());

    match plataforma {
        Some(p) if p.eq_ignore_ascii_case("wayland") => BackendGrafico::Wayland,
        Some(p) if p.eq_ignore_ascii_case("xcb") => {
            if sessao_wayland || tem_wayland_display {
                BackendGrafico::XWayland
            } else {
                BackendGrafico::X11
            }
        }
        Some(p) => BackendGrafico::Outro(p.to_string()),
        // Sem Qt (ex.: CLI `diagnostico`): infere pelo ambiente disponível.
        None if tem_wayland_display => BackendGrafico::Wayland,
        None if tem_display => {
            if sessao_wayland {
                BackendGrafico::XWayland
            } else {
                BackendGrafico::X11
            }
        }
        None => BackendGrafico::Outro("desconhecido".to_string()),
    }
}

/// Classifica o backend gráfico do processo atual.
pub fn backend_grafico() -> BackendGrafico {
    let plataforma = plataforma_qt();
    let sessao = std::env::var("XDG_SESSION_TYPE").ok();
    let nao_vazio = |nome: &str| {
        std::env::var_os(nome)
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    };
    classificar_backend(
        plataforma.as_deref(),
        sessao.as_deref(),
        nao_vazio("WAYLAND_DISPLAY"),
        nao_vazio("DISPLAY"),
    )
}

cpp! {{
    #include <QGuiApplication>
    #include <QWindow>
    #include <QClipboard>
    #include <QScreen>
    #include <QString>
}}

/// Obtém o XID da janela Qt principal, quando o backend gráfico é X11/xcb.
pub fn xid_janela_principal() -> Option<u64> {
    let xid = unsafe {
        cpp!([ ] -> u64 as "quint64" {
            if (QGuiApplication::platformName() != QLatin1String("xcb"))
                return 0;
            QWindow *alvo = QGuiApplication::focusWindow();
            // Qt6: no activeWindow(); focusWindow/topLevelWindows are enough.
            if (!alvo) {
                for (QWindow *w : QGuiApplication::topLevelWindows()) {
                    if (w && w->isVisible()) {
                        alvo = w;
                        break;
                    }
                }
            }
            if (!alvo)
                return 0;
            while (alvo->transientParent())
                alvo = alvo->transientParent();
            if (!alvo->handle())
                return 0;
            return static_cast<quint64>(alvo->winId());
        })
    };
    if xid != 0 {
        Some(xid)
    } else {
        None
    }
}

/// Coloca texto na área de transferência do Qt.
pub fn copiar_texto(texto: &str) {
    let texto = QString::from(texto);
    unsafe {
        cpp!([texto as "QString"] {
            if (QClipboard *cb = QGuiApplication::clipboard())
                cb->setText(texto);
        });
    }
}

/// Encerra a aplicação Qt.
pub fn encerrar_aplicacao() {
    unsafe {
        cpp!([] {
            if (auto *app = QCoreApplication::instance()) {
                app->quit();
            }
        });
    }
}

/// Janela X11 filha usada para embutir o mpv dentro da interface Qt.
pub struct JanelaVideo {
    display: *mut Display,
    janela: u64,
    visivel: Cell<bool>,
}

impl JanelaVideo {
    pub fn criar(parent_xid: u64, x: i32, y: i32, largura: u32, altura: u32) -> Option<Self> {
        if parent_xid == 0 {
            return None;
        }
        unsafe {
            let display = XOpenDisplay(std::ptr::null());
            if display.is_null() {
                return None;
            }
            let handler_anterior = XSetErrorHandler(ignorar_erro_x11);
            let janela_filha = XCreateSimpleWindow(
                display,
                parent_xid,
                x,
                y,
                largura.max(1),
                altura.max(1),
                0,
                0,
                0,
            );
            if janela_filha == 0 {
                XSetErrorHandler(handler_anterior);
                XCloseDisplay(display);
                return None;
            }
            let fundo = if profundidade(display, janela_filha) >= 32 {
                0xFF00_0000
            } else {
                0
            };
            XSetWindowBackground(display, janela_filha, fundo);
            XClearWindow(display, janela_filha);
            XSync(display, 0);
            XSetErrorHandler(handler_anterior);

            Some(Self {
                display,
                janela: janela_filha,
                visivel: Cell::new(false),
            })
        }
    }

    pub fn id(&self) -> u64 {
        self.janela
    }

    pub fn ajustar(&self, x: i32, y: i32, largura: u32, altura: u32) {
        unsafe {
            XMoveResizeWindow(
                self.display,
                self.janela,
                x,
                y,
                largura.max(1),
                altura.max(1),
            );
            XFlush(self.display);
        }
    }

    pub fn ocultar(&self) {
        if !self.visivel.get() {
            return;
        }
        unsafe {
            XUnmapWindow(self.display, self.janela);
            XFlush(self.display);
        }
        self.visivel.set(false);
    }

    pub fn mostrar(&self) {
        if self.visivel.get() {
            return;
        }
        unsafe {
            XMapWindow(self.display, self.janela);
            XRaiseWindow(self.display, self.janela);
            XFlush(self.display);
        }
        self.visivel.set(true);
    }
}

impl Drop for JanelaVideo {
    fn drop(&mut self) {
        unsafe {
            if !self.display.is_null() && self.janela != 0 {
                XDestroyWindow(self.display, self.janela);
                XFlush(self.display);
            }
            if !self.display.is_null() {
                XCloseDisplay(self.display);
            }
        }
    }
}

fn profundidade(display: *mut Display, janela: u64) -> u32 {
    let mut raiz = 0u64;
    let mut x = 0i32;
    let mut y = 0i32;
    let mut largura = 0u32;
    let mut altura = 0u32;
    let mut borda = 0u32;
    let mut profundidade = 0u32;
    unsafe {
        XGetGeometry(
            display,
            janela,
            &mut raiz,
            &mut x,
            &mut y,
            &mut largura,
            &mut altura,
            &mut borda,
            &mut profundidade,
        );
    }
    profundidade
}

#[cfg(test)]
mod testes {
    use super::{classificar_backend, BackendGrafico};

    #[test]
    fn classifica_x11_e_xwayland_pelo_plugin_xcb() {
        assert_eq!(
            classificar_backend(Some("xcb"), Some("x11"), false, true),
            BackendGrafico::X11
        );
        assert_eq!(
            classificar_backend(Some("xcb"), None, false, true),
            BackendGrafico::X11
        );
        assert_eq!(
            classificar_backend(Some("xcb"), Some("wayland"), true, true),
            BackendGrafico::XWayland
        );
        assert_eq!(
            classificar_backend(Some("xcb"), None, true, false),
            BackendGrafico::XWayland
        );
    }

    #[test]
    fn classifica_wayland_nativo_e_outros_plugins() {
        assert_eq!(
            classificar_backend(Some("wayland"), Some("wayland"), true, false),
            BackendGrafico::Wayland
        );
        // O plugin Qt manda, mesmo que a sessão reporte outro tipo.
        assert_eq!(
            classificar_backend(Some("wayland"), Some("x11"), true, true),
            BackendGrafico::Wayland
        );
        assert_eq!(
            classificar_backend(Some("offscreen"), None, false, false),
            BackendGrafico::Outro("offscreen".to_string())
        );
        assert_eq!(
            classificar_backend(Some("  "), Some("x11"), false, true),
            BackendGrafico::X11
        );
    }

    #[test]
    fn sem_qt_infere_pelo_ambiente() {
        assert_eq!(
            classificar_backend(None, Some("wayland"), true, true),
            BackendGrafico::Wayland
        );
        assert_eq!(
            classificar_backend(None, Some("x11"), false, true),
            BackendGrafico::X11
        );
        assert_eq!(
            classificar_backend(None, Some("wayland"), false, true),
            BackendGrafico::XWayland
        );
        assert_eq!(
            classificar_backend(None, None, false, false),
            BackendGrafico::Outro("desconhecido".to_string())
        );
    }

    #[test]
    fn rotulos_e_modo_de_embed_sao_coerentes() {
        assert!(BackendGrafico::X11.modo_embed().contains("embutido"));
        assert!(BackendGrafico::XWayland.modo_embed().contains("embutido"));
        assert!(BackendGrafico::Wayland
            .modo_embed()
            .contains("janela externa"));
        assert!(BackendGrafico::Wayland.rotulo().contains("Wayland"));
        assert!(BackendGrafico::XWayland.rotulo().contains("XWayland"));
        assert!(BackendGrafico::Outro("offscreen".to_string())
            .rotulo()
            .contains("offscreen"));
    }
}

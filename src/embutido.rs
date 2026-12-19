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
    fn XDefineCursor(display: *mut Display, window: u64, cursor: u64) -> i32;
    fn XUndefineCursor(display: *mut Display, window: u64) -> i32;
    fn XCreateBitmapFromData(
        display: *mut Display,
        drawable: u64,
        data: *const i8,
        width: u32,
        height: u32,
    ) -> u64;
    fn XCreatePixmapCursor(
        display: *mut Display,
        source: u64,
        mask: u64,
        foreground: *mut XColor,
        background: *mut XColor,
        x: u32,
        y: u32,
    ) -> u64;
    fn XFreePixmap(display: *mut Display, pixmap: u64) -> i32;
    fn XFreeCursor(display: *mut Display, cursor: u64) -> i32;
    fn XQueryTree(
        display: *mut Display,
        window: u64,
        root: *mut u64,
        parent: *mut u64,
        children: *mut *mut u64,
        nchildren: *mut u32,
    ) -> i32;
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
    fn XFree(data: *mut c_void) -> i32;
}

#[repr(C)]
struct XColor {
    pixel: u64,
    red: u16,
    green: u16,
    blue: u16,
    flags: u8,
    pad: u8,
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
    cursor_vazio: Cell<u64>,
    cursor_oculto: Cell<bool>,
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
                cursor_vazio: Cell::new(0),
                cursor_oculto: Cell::new(false),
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

    /// Oculta ou restaura o ponteiro sobre a área do vídeo (janela filha do
    /// mpv inclusa). Usado pelo auto-hide da tela cheia.
    pub fn definir_cursor_oculto(&self, oculto: bool) {
        if self.cursor_oculto.get() == oculto {
            return;
        }
        unsafe {
            let handler_anterior = XSetErrorHandler(ignorar_erro_x11);
            let mut aplicado = false;
            if oculto {
                let mut cursor = self.cursor_vazio.get();
                if cursor == 0 {
                    let vazio = [0u8; 1];
                    let bitmap = XCreateBitmapFromData(
                        self.display,
                        self.janela,
                        vazio.as_ptr() as *const i8,
                        1,
                        1,
                    );
                    if bitmap != 0 {
                        let mut cor = XColor {
                            pixel: 0,
                            red: 0,
                            green: 0,
                            blue: 0,
                            flags: 0,
                            pad: 0,
                        };
                        cursor = XCreatePixmapCursor(
                            self.display,
                            bitmap,
                            bitmap,
                            &mut cor,
                            &mut cor,
                            0,
                            0,
                        );
                        XFreePixmap(self.display, bitmap);
                        if cursor != 0 {
                            self.cursor_vazio.set(cursor);
                        }
                    }
                }
                if cursor != 0 {
                    aplicar_cursor_arvore(self.display, self.janela, cursor);
                    aplicado = true;
                }
            } else {
                aplicar_cursor_arvore(self.display, self.janela, 0);
                aplicado = true;
            }
            XSync(self.display, 0);
            XSetErrorHandler(handler_anterior);
            if aplicado {
                self.cursor_oculto.set(oculto);
            }
        }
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

/// Aplica o cursor (ou restaura a herança com `cursor == 0`) na janela e em
/// todos os filhos já criados (o mpv cria a janela de vídeo dentro dela).
unsafe fn aplicar_cursor_arvore(display: *mut Display, janela: u64, cursor: u64) {
    if cursor == 0 {
        XUndefineCursor(display, janela);
    } else {
        XDefineCursor(display, janela, cursor);
    }

    let mut raiz = 0u64;
    let mut pai = 0u64;
    let mut filhos: *mut u64 = std::ptr::null_mut();
    let mut total = 0u32;
    if XQueryTree(
        display,
        janela,
        &mut raiz,
        &mut pai,
        &mut filhos,
        &mut total,
    ) == 0
        || filhos.is_null()
    {
        return;
    }
    for indice in 0..total as usize {
        let filho = *filhos.add(indice);
        aplicar_cursor_arvore(display, filho, cursor);
    }
    XFree(filhos as *mut c_void);
}

impl Drop for JanelaVideo {
    fn drop(&mut self) {
        unsafe {
            if !self.display.is_null() && self.janela != 0 {
                XDestroyWindow(self.display, self.janela);
                XFlush(self.display);
            }
            let cursor = self.cursor_vazio.get();
            if !self.display.is_null() && cursor != 0 {
                XFreeCursor(self.display, cursor);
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

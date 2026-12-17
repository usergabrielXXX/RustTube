// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

#![allow(dead_code)]
use std::cell::Cell;
use std::ffi::c_void;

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

fn nome_backend_x11(tipo_superficie: &str) -> bool {
    tipo_superficie == "GdkX11Surface" || tipo_superficie.contains("X11")
}

fn plataforma_x11(nome: &str) -> bool {
    nome.eq_ignore_ascii_case("xcb")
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
    use super::{nome_backend_x11, plataforma_x11};

    #[test]
    fn detecta_backend_x11_pelo_tipo_da_surface() {
        assert!(nome_backend_x11("GdkX11Surface"));
        assert!(nome_backend_x11("GdkX11Toplevel"));
        assert!(!nome_backend_x11("GdkWaylandSurface"));
        assert!(!nome_backend_x11(""));
        assert!(plataforma_x11("xcb"));
        assert!(!plataforma_x11("wayland"));
    }
}

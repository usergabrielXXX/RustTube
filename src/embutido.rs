// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

#![allow(dead_code)]
use std::cell::Cell;
use std::ffi::c_void;

use relm4::gtk;
use relm4::gtk::glib::object::{ObjectExt, ObjectType};
use relm4::gtk::prelude::{NativeExt, WidgetExt};

type Display = c_void;
type GdkSurface = c_void;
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

#[link(name = "gtk-4")]
extern "C" {
    fn gdk_x11_surface_get_xid(surface: *mut GdkSurface) -> u64;
}

fn nome_backend_x11(tipo_superficie: &str) -> bool {
    tipo_superficie == "GdkX11Surface" || tipo_superficie.contains("X11")
}

fn backend_x11(surface: &gtk::gdk::Surface) -> bool {
    // Evita chamar API X11 em superfícies Wayland (ou outro backend).
    let tipo = surface.type_().name().to_string();
    nome_backend_x11(&tipo)
}

/// Janela X11 filha usada para embutir o mpv dentro da interface.
pub struct JanelaVideo {
    display: *mut Display,
    janela: u64,
    visivel: Cell<bool>,
}

impl JanelaVideo {
    pub fn criar(janela: &gtk::ApplicationWindow, area: &gtk::DrawingArea) -> Option<Self> {
        unsafe {
            let surface = janela.surface()?;
            if !backend_x11(&surface) {
                return None;
            }

            let xid = gdk_x11_surface_get_xid(surface.as_ptr() as *mut GdkSurface);
            if xid == 0 {
                return None;
            }

            let display = XOpenDisplay(std::ptr::null());
            if display.is_null() {
                return None;
            }

            let Some((x, y, largura, altura)) = geometria(area, janela) else {
                XCloseDisplay(display);
                return None;
            };

            // Evita que erros X11 não fatais encerrem o processo durante a
            // criação/sincronização. O handler anterior é restaurado ao final.
            let handler_anterior = XSetErrorHandler(ignorar_erro_x11);

            let janela_filha =
                XCreateSimpleWindow(display, xid, x, y, largura.max(1), altura.max(1), 0, 0, 0);

            if janela_filha == 0 {
                XSetErrorHandler(handler_anterior);
                XCloseDisplay(display);
                return None;
            }

            // A janela herda o visual RGBA do GTK. Num visual de 32 bits o
            // pixel 0 tem alfa zero e deixa o desktop aparecer; por isso o
            // fundo precisa ser preto opaco (0xFF000000). Em visuais de 24
            // bits o preto comum (0) já é opaco.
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

    pub fn ajustar(&self, janela: &gtk::ApplicationWindow, area: &gtk::DrawingArea) {
        let Some((x, y, largura, altura)) = geometria(area, janela) else {
            return;
        };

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

/// Profundidade do visual da janela; 32 significa RGBA com alfa.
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

fn geometria(
    area: &gtk::DrawingArea,
    janela: &gtk::ApplicationWindow,
) -> Option<(i32, i32, u32, u32)> {
    let ponto = area.compute_point(janela, &gtk::graphene::Point::new(0.0, 0.0))?;
    let escala = janela.scale_factor() as f64;
    let x = (f64::from(ponto.x()) * escala).round() as i32;
    let y = (f64::from(ponto.y()) * escala).round() as i32;
    let largura = (f64::from(area.width()) * escala).round().max(1.0) as u32;
    let altura = (f64::from(area.height()) * escala).round().max(1.0) as u32;
    Some((x, y, largura, altura))
}

#[cfg(test)]
mod testes {
    use super::nome_backend_x11;

    #[test]
    fn detecta_backend_x11_pelo_tipo_da_surface() {
        assert!(nome_backend_x11("GdkX11Surface"));
        assert!(nome_backend_x11("GdkX11Toplevel"));
        assert!(!nome_backend_x11("GdkWaylandSurface"));
        assert!(!nome_backend_x11(""));
    }
}

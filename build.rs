// SPDX-License-Identifier: MIT
// Copyright (c) 2026 RustTube contributors

fn main() {
    let mut config = cpp_build::Config::new();

    // qttypes/qmetaobject export these env vars.
    let qt_include_path = std::env::var("DEP_QT_INCLUDE_PATH").unwrap_or_default();
    let qt_library_path = std::env::var("DEP_QT_LIBRARY_PATH").unwrap_or_default();
    let qt_compile_flags = std::env::var("DEP_QT_COMPILE_FLAGS").unwrap_or_default();

    for flag in qt_compile_flags.split_terminator(';') {
        if !flag.is_empty() {
            config.flag(flag);
        }
    }

    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    if !qt_include_path.is_empty() {
        roots.push(std::path::PathBuf::from(&qt_include_path));
    }
    // Common system locations (Qt6 on Debian/Ubuntu)
    for p in [
        "/usr/include/x86_64-linux-gnu/qt6",
        "/usr/include/qt6",
        "/usr/include/qt",
    ] {
        let pb = std::path::PathBuf::from(p);
        if pb.exists() {
            roots.push(pb);
        }
    }

    for root in roots {
        config.include(&root);
        for sub in ["QtCore", "QtGui", "QtQuick", "QtQml", "QtWidgets"] {
            let p = root.join(sub);
            if p.exists() {
                config.include(&p);
            }
        }
    }

    if !qt_library_path.is_empty() {
        println!("cargo:rustc-link-search={qt_library_path}");
    }

    config.build("src/main.rs");

    println!("cargo:rerun-if-changed=src/embutido.rs");
    println!("cargo:rerun-if-changed=build.rs");
}

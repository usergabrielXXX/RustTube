# Interface QML (Qt6)

A interface gráfica do RustTube usa **Qt6 + QML** via crate Rust `qmetaobject`.

## Arquivos

- `gui/qml/Main.qml`: janela principal, layout, diálogos e bindings com o backend Rust.
- `src/interface/mod.rs`: objeto `Backend` (QObject) exposto ao QML como `backend`.
- `src/interface/*.rs`: lógica de listas, reprodução, sugestões, diálogos e serialização.

## Como executar

```bash
cargo run -- interface
```

## Notas

- O player usa `mpv` (IPC) e embute vídeo via janela X11 filha (`--wid`) quando
  o Qt está no plugin `xcb` (X11 ou XWayland).
- Em Wayland nativo (Qt `wayland`), o app usa o fallback de janela externa do mpv;
  o diagnóstico mostra o backend gráfico e o modo de embed em uso.
- O backend expõe estado para o QML principalmente via propriedades JSON (`*_json`) e métodos `qt_method!`.

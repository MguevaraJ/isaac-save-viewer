# Isaac Save Viewer

Aplicación nativa en Rust (`eframe` + `egui`) y compilada a **WebAssembly (WASM)** para visualizar partidas guardadas de **The Binding of Isaac** (*Rebirth 06R*, *Afterbirth 08R*, *AB+/Repentance 09R* y *Repentance+ 10R*), replicando 1:1 las pantallas, animaciones, tipografía pixel-art y spritesheets oficiales.

**Versión Web (GitHub Pages):** https://mguevaraj.github.io/isaac-save-viewer/

## Características

- **Paridad 1:1 Escritorio y Navegador**: El mismo motor de renderizado en Rust (`world_render.rs`, `camera3d.rs`, `anm2.rs`, `bmfont.rs`, `hand_font.rs`) corre en nativo y en WebGL2/WASM.
- **Todas las pantallas oficiales**: Title, File Select (hasta 3 slots con persistencia local), Main Menu, Who Am I (rueda 3D de los 34 personajes Normal + Tainted con Post-It interactivo), Character Unlocks (filtros `ALL / FALTA / HARD / GREED / GRAL`), Stuff I Found (Items), Secrets, Challenges, Bestiary y buscador pixel-art nativo (`/` o `Ctrl+F`).
- **Room Scanner (Asesor de Ítems)**:
  - **Escritorio**: 100% offline con `log.txt` en vivo, atajos globales X11 (`F8`/`F9`), descripciones External Item Descriptions y Ollama Vision local.
  - **Navegador**: Arrastra o sube tu `log.txt` o captura `.png` para ver personaje, ítems y fichas EID en español (con conexión opcional a Ollama local si ejecutas `OLLAMA_ORIGINS=* ollama serve`).
- **Exportar Repentance (09R)**: Conversión de partidas Repentance+ (`10R`) a `09R` directamente en escritorio o descarga en navegador.

## Uso en Escritorio

```bash
cargo test --offline
cargo build --release --offline
./target/release/isaac-save-viewer
```

Verificación visual offline (24 capturas):

```bash
./target/release/isaac-save-viewer --render-previews /tmp/isaac_previews
```

## Compilar Bundle Web (WASM)

Requiere el target `wasm32-unknown-unknown` y `wasm-bindgen-cli`:

```bash
rustup target add wasm32-unknown-unknown
./scripts/build_web.sh
```

> **Nota**: La rama `main` no incluye assets propietarios del juego; `scripts/build_web.sh` los lee de tu caché local (`~/.cache/isaac-save-viewer/game_assets`) al generar `dist/`.

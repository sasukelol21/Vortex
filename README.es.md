<p align="center">
  <img src="assets/vortex-icon.png" alt="Vortex" width="96" />
</p>

<h1 align="center">Vortex</h1>

<p align="center">
  Reproductor de música nativo para Windows y Android, hecho en Rust y Kotlin.<br />
  <a href="https://sasukelol21.github.io/Vortex/">Web oficial</a> ·
  <a href="https://github.com/sasukelol21/Vortex/releases">Descargas</a> ·
  <a href="README.md">English</a> · <strong>Español</strong>
</p>

---

## Descarga

Los instaladores están en la sección de [Releases](https://github.com/sasukelol21/Vortex/releases):

- **Windows (64-bit):** `Vortex-Setup-1.1.1.exe`
- **Android (8.0+):** `Vortex-Mobile-1.1.0.apk`

## Capturas

### Windows

<p align="center">
  <img src="assets/screenshots/pc-home.jpg" alt="Inicio de Vortex en Windows" width="100%" />
</p>

<p align="center">
  <img src="assets/screenshots/pc-profiles.jpg" alt="Selector de perfiles de Vortex en Windows" width="85%" />
</p>

### Android

<p align="center">
  <img src="assets/screenshots/mobile-home.jpg" alt="Inicio de Vortex en Android" width="240" />
  &nbsp;&nbsp;&nbsp;
  <img src="assets/screenshots/mobile-profiles.jpg" alt="Selector de perfiles de Vortex en Android" width="240" />
</p>

## Qué trae

### Escritorio (`desktop/`)
Hecho 100 % en Rust (`iced`, `wgpu`, `rodio`, `rusqlite`, `lofty`) con núcleo nativo integrado en un solo proceso, consumo mínimo (~45–65 MB de RAM), sin Electron ni procesos externos.

- Búsqueda y reproducción directa desde YouTube Music, SoundCloud y carpetas locales.
- Perfiles independientes al abrir la app (cada perfil tiene su propia base de datos SQLite con playlists, Me gusta, historial, estadísticas, tema, diseño de inicio y ecualizador).
- Ecualizador de 10 bandas en tiempo real, velocidad, tono, reverb, sonido espacial (4D/8D/16D), temporizador y momentos.
- Letras sincronizadas (LRCLIB y archivos `.lrc` locales).
- Importación de playlists desde Spotify, YouTube, SoundCloud y archivos `.m3u8` / `.csv` / `.json`.
- Integración nativa con Windows SMTC (compatible con Wallpaper Engine, controles multimedia y pantalla de bloqueo) y modo Notch / Dynamic Island.
- Varios temas en modo oscuro y claro (incluidos 9 tonos morados), cambio de idioma Español/Inglés en vivo, 4 diseños de inicio, actualizaciones integradas en 1 clic y selector de motor gráfico (OpenGL, Ultra-ligero CPU, Vulkan, DX12).

### Android (`mobile/`)
Escrito desde cero en Kotlin, Jetpack Compose y AndroidX Media3 (`ExoPlayer`).

- Reproducción en segundo plano con controles en pantalla de bloqueo, notificación y auriculares Bluetooth (al cerrar la app desde recientes se detiene el audio).
- Perfiles independientes al iniciar con foto de cantante (playlists, Me gusta, historial, estadísticas y tema por perfil).
- Búsqueda y reproducción en YouTube Music, SoundCloud y música local del teléfono (`MediaStore`).
- Importación de playlists, álbumes y canciones desde Spotify (también desde *Compartir → Vortex* en la app de Spotify) y YouTube.
- Letras sincronizadas con salto al tocar cada verso, ecualizador nativo de 5 bandas, control de velocidad/tono y temporizador.
- Enlaces compartidos `vortex://share` compatibles con la versión de PC y actualizador integrado.

## Estructura del repositorio

```text
Vortex/
├── desktop/    # Aplicación de escritorio en Rust + instalador de Windows
├── mobile/     # Aplicación de Android en Kotlin + Jetpack Compose
├── docs/       # Página web (GitHub Pages, ES / EN)
└── assets/     # Icono oficial y capturas
```

## Compilar desde el código

### Windows (`desktop/`)
Necesitas Rust (toolchain MSVC) y el SDK de Windows (`rc.exe`):

```bash
cd desktop
cargo build --release
```

El binario queda en `desktop/target/release/vortex.exe`.

### Android (`mobile/`)
Necesitas JDK 17/21 y Android SDK 35:

```bash
cd mobile
gradle assembleRelease
```

El APK se genera en `mobile/app/build/outputs/apk/release/`.

## Créditos y licencia

Creado por **sasukelol21**.

Tanto la versión de escritorio (`desktop/`) como la de Android (`mobile/`) están desarrolladas de forma independiente y se publican con **todos los derechos reservados (*Source-Available*)** (ver [LICENSE](LICENSE)): código público para transparencia y uso personal, sin redistribución, copias ni uso comercial sin permiso previo por escrito.

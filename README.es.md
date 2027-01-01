<p align="center">
  <img src="assets/vortex-icon.png" alt="Vortex" width="96" />
</p>

<h1 align="center">Vortex</h1>

<p align="center">
  Reproductor de música nativo para Windows y Android, hecho en Rust y Kotlin.<br />
  <a href="https://sasukelol21.github.io/Vortex/">Web oficial</a> ·
  <a href="https://github.com/sasukelol21/Vortex/releases">Descargas</a> ·
  <a href="https://discord.gg/WrN2kkUgRm">Discord</a> ·
  <a href="README.md">English</a> · <strong>Español</strong>
</p>

---

## Descarga

Los instaladores están en la sección de [Releases](https://github.com/sasukelol21/Vortex/releases/latest):

- **Windows — Vortex Clásico (64-bit):** [`Vortex-Setup-1.3.0.exe`](https://github.com/sasukelol21/Vortex/releases/latest/download/Vortex-Setup-1.3.0.exe)
- **Windows — Vortex Tempest Edition (64-bit):** [`Vortex-Tempest-Instalador-1.3.0.exe`](https://github.com/sasukelol21/Vortex/releases/latest/download/Vortex-Tempest-Instalador-1.3.0.exe) *(interfaz rediseñada Tempest — conserva todos tus perfiles y listas)*
- **Android (8.0+):** [`Vortex-Mobile-1.3.2.apk`](https://github.com/sasukelol21/Vortex/releases/latest/download/Vortex-Mobile-1.3.2.apk)
- **Pack de Estilos opcional (PC Clásico):** [`styles-pack.json`](https://github.com/sasukelol21/Vortex/releases/latest/download/styles-pack.json) *(se instala en 1 clic desde Ajustes → Tema)*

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

- Búsqueda y reproducción directa desde YouTube Music, SoundCloud y carpetas locales, además de páginas de artista con discografía completa.
- Perfiles independientes al abrir la app (cada perfil tiene su propia base de datos SQLite con playlists, Me gusta, historial, estadísticas, tema, diseño de inicio y ecualizador).
- Ecualizador de 10 bandas en tiempo real con espectro en vivo y limitador suave, velocidad, tono, reverb, sonido espacial (4D/8D/16D), temporizador y momentos.
- Letras sincronizadas a pantalla completa (LRCLIB y archivos `.lrc` locales), aurora reactiva a los graves, calidad HD de portadas seleccionable y descarga permanente de playlists sin conexión.
- Importación rápida de playlists desde Spotify (hasta 2.000 canciones), YouTube, SoundCloud y archivos `.m3u8` / `.csv` / `.json`.
- Integración nativa con Windows SMTC (compatible con Wallpaper Engine, controles multimedia y pantalla de bloqueo), cola flotante y modo Notch / Dynamic Island.
- 27 paletas de color (claro y oscuro), cambio de idioma Español/Inglés en vivo, Pack de Estilos descargable opcional (*Liquid Glass*, *Glow*, modos *Aura* y *Arcade*), actualizaciones en 1 clic con avisos nativos de Windows y selector de motor gráfico (OpenGL, Ultra-ligero CPU, Vulkan, DX12).

### Vortex Tempest Edition (`desktop/` · `--features tempest`)
El mismo motor de audio nativo y ultraligero en Rust, con una interfaz completamente rediseñada y su propio instalador y actualizador:

- Diseño moderno con tipografía **Outfit**, identidad visual HD y estilos/temas personalizados de Tempest.
- Páginas rediseñadas de Inicio, Búsqueda, Biblioteca, Artista, Álbum, Cola, menús contextuales y Ajustes.
- Se instala directamente encima de Vortex Clásico conservando el 100 % de tus perfiles, favoritos, playlists y ajustes.
- Actualizador independiente con verificación SHA-256: Clásico solo instala actualizaciones Clásico y Tempest solo actualizaciones Tempest.

### Android (`mobile/`)
Escrito desde cero en Kotlin, Jetpack Compose y AndroidX Media3 (`ExoPlayer`).

- Reproducción continua sin cortes en segundo plano con controles en pantalla de bloqueo, notificación y Bluetooth (sigue sonando incluso al quitar la app de recientes, además de descargas sin conexión).
- Perfiles independientes al iniciar con foto de cantante (playlists, Me gusta, historial, estadísticas y 20 paletas de tema por perfil).
- Búsqueda rápida en YouTube Music, SoundCloud y música local del teléfono (`MediaStore`), más páginas de artista con toda su discografía (>100 canciones), filtro interno y artistas similares.
- Importación rápida de playlists de Spotify hasta 2.000 pistas (también desde *Compartir → Vortex* en la app de Spotify) y playlists de YouTube.
- Letras sincronizadas con salto al tocar cada verso, ecualizador nativo de 5 bandas, control de velocidad/tono y temporizador.
- Enlaces compartidos `vortex://share` compatibles con la versión de PC, actualizador integrado y notificaciones push instantáneas de nuevas versiones.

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
cargo build --release                     # Vortex Clásico
cargo build --release --features tempest  # Vortex Tempest Edition
```

El binario queda en `desktop/target/release/vortex.exe`.

### Vortex Tempest Edition (`desktop/` · `--features tempest`)
El mismo motor de audio nativo y ultraligero en Rust, con una interfaz completamente rediseñada y su propio instalador y actualizador:

- Diseño moderno con tipografía **Outfit**, identidad visual HD y estilos/temas personalizados de Tempest.
- Páginas rediseñadas de Inicio, Búsqueda, Biblioteca, Artista, Álbum, Cola, menús contextuales y Ajustes.
- Se instala directamente encima de Vortex Clásico conservando el 100 % de tus perfiles, favoritos, playlists y ajustes.
- Actualizador independiente con verificación SHA-256: Clásico solo instala actualizaciones Clásico y Tempest solo actualizaciones Tempest.

### Android (`mobile/`)
Necesitas JDK 17/21 y Android SDK 35:

```bash
cd mobile
gradle assembleRelease
```

El APK se genera en `mobile/app/build/outputs/apk/release/`.

## Soporte y comunidad

¿Necesitas ayuda, quieres reportar un error o proponer mejoras? Únete al servidor oficial de Discord: [discord.gg/WrN2kkUgRm](https://discord.gg/WrN2kkUgRm).

## Créditos y licencia

Creado por **sasukelol21**.

Tanto la versión de escritorio (`desktop/`) como la de Android (`mobile/`) están desarrolladas de forma independiente y se publican con **todos los derechos reservados (*Source-Available*)** (ver [LICENSE](LICENSE)): código público para transparencia y uso personal, sin redistribución, copias ni uso comercial sin permiso previo por escrito.

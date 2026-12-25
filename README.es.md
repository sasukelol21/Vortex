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

- **Windows (64-bit):** `Vortex-Setup-1.0.0.exe`
- **Android (8.0+):** `Vortex-Mobile-1.0.8.apk`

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
Hecho en Rust con `iced`, `wgpu` y `rodio`, pensando en que consuma poca RAM (~50–80 MB) y no dependa de Electron.

- Búsqueda y reproducción directa desde YouTube Music, SoundCloud y carpetas locales.
- Perfiles al abrir la app (cada perfil guarda su tema, diseño de inicio y ecualizador).
- Ecualizador de 10 bandas en tiempo real, velocidad, tono, reverb, sonido espacial (4D/8D/16D), temporizador y momentos.
- Letras sincronizadas (LRCLIB y archivos `.lrc` locales).
- Importación de playlists desde Spotify, YouTube, SoundCloud y archivos `.m3u8` / `.csv` / `.json`.
- Integración nativa con Windows SMTC (compatible con Wallpaper Engine, controles multimedia y pantalla de bloqueo) y modo Notch / Dynamic Island.
- Varios temas en modo oscuro y claro (incluidos 9 tonos morados), cambio de idioma Español/Inglés en vivo, 4 diseños de inicio y selector de motor gráfico (OpenGL, Ultra-ligero CPU, Vulkan, DX12).

### Android (`mobile/`)
Escrito desde cero en Kotlin, Jetpack Compose y AndroidX Media3 (`ExoPlayer`).

- Reproducción en segundo plano con controles en pantalla de bloqueo, notificación y auriculares Bluetooth (al cerrar la app desde recientes se detiene el audio).
- Perfiles independientes al iniciar (playlists, Me gusta, historial, estadísticas y tema por perfil).
- Búsqueda de canciones, artistas y álbumes, más escaneo de música local del teléfono (`MediaStore`).
- Importación de playlists, álbumes y canciones desde Spotify (también desde *Compartir → Vortex* en la app de Spotify) y YouTube.
- Letras sincronizadas con salto al tocar cada verso, ecualizador nativo de 5 bandas, control de velocidad/tono y temporizador.
- Enlaces compartidos `vortex://share` compatibles con la versión de PC.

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

- **Escritorio (`desktop/`):** Usa el motor `nuvo-core` compilado desde [Nuvo v0.5.3 (`c03e44b`)](https://github.com/Ziuziuk-Denys/Nuvo/tree/c03e44b5c1e0ca145a71b4b612815122642d91ed) (Denys Ziuziuk y colaboradores), distribuido bajo **GNU AGPL-3.0-or-later** (ver [LICENSE](LICENSE) y [NOTICE](NOTICE)).
- **Android (`mobile/`):** Escrito de forma independiente sin código ni binarios de Nuvo. Código visible con **todos los derechos reservados** (ver [mobile/LICENSE](mobile/LICENSE)): público para transparencia y uso personal, sin redistribución ni uso comercial sin permiso.

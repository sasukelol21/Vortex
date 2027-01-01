<p align="center">
  <img src="assets/vortex-icon.png" alt="Vortex" width="96" />
</p>

<h1 align="center">Vortex</h1>

<p align="center">
  Native music player for Windows and Android, built with Rust and Kotlin.<br />
  <a href="https://sasukelol21.github.io/Vortex/">Website</a> ·
  <a href="https://github.com/sasukelol21/Vortex/releases">Downloads</a> ·
  <a href="https://discord.gg/WrN2kkUgRm">Discord</a> ·
  <strong>English</strong> · <a href="README.es.md">Español</a>
</p>

---

## Download

Installers are available under [Releases](https://github.com/sasukelol21/Vortex/releases/latest):

- **Windows — Vortex Classic (64-bit):** [`Vortex-Setup-1.3.0.exe`](https://github.com/sasukelol21/Vortex/releases/latest/download/Vortex-Setup-1.3.0.exe)
- **Windows — Vortex Tempest Edition (64-bit):** [`Vortex-Tempest-Instalador-1.3.0.exe`](https://github.com/sasukelol21/Vortex/releases/latest/download/Vortex-Tempest-Instalador-1.3.0.exe) *(redesigned Tempest interface — keeps all your profiles and playlists)*
- **Android (8.0+):** [`Vortex-Mobile-1.3.2.apk`](https://github.com/sasukelol21/Vortex/releases/latest/download/Vortex-Mobile-1.3.2.apk)
- **Optional Styles Pack (PC Classic):** [`styles-pack.json`](https://github.com/sasukelol21/Vortex/releases/latest/download/styles-pack.json) *(installable in 1 click from Settings → Theme)*

## Screenshots

### Windows

<p align="center">
  <img src="assets/screenshots/pc-home.jpg" alt="Vortex Desktop Home" width="100%" />
</p>

<p align="center">
  <img src="assets/screenshots/pc-profiles.jpg" alt="Vortex Desktop Profile Picker" width="85%" />
</p>

### Android

<p align="center">
  <img src="assets/screenshots/mobile-home.jpg" alt="Vortex Mobile Home" width="240" />
  &nbsp;&nbsp;&nbsp;
  <img src="assets/screenshots/mobile-profiles.jpg" alt="Vortex Mobile Profile Picker" width="240" />
</p>

## Features

### Desktop (`desktop/`)
Written in 100% pure Rust (`iced`, `wgpu`, `rodio`, `rusqlite`, `lofty`) with its own built-in native core — single process, low memory usage (~45–65 MB RAM), no Electron, and no external backend sidecars.

- Direct search and playback from YouTube Music, SoundCloud, and local folders, plus full artist pages with complete discographies.
- Independent profiles on startup (each profile has its own SQLite library, playlists, likes, history, stats, theme, home layout, and equalizer).
- Real-time 10-band equalizer with live spectrum and soft limiter, speed/pitch controls, reverb, spatial audio (4D/8D/16D), sleep timer, and track moments.
- Full-screen synced lyrics (LRCLIB and local `.lrc` files), bass-reactive aurora, selectable HD cover quality, and permanent offline playlist downloads.
- Fast playlist imports from Spotify (up to 2,000 tracks), YouTube, SoundCloud, and `.m3u8` / `.csv` / `.json` files.
- Native Windows SMTC support (works with Wallpaper Engine, media keys, and lock screen), floating queue drawer, and Notch / Dynamic Island mode.
- 27 color palettes (light and dark), live Spanish/English switcher, optional downloadable Styles Pack (*Liquid Glass*, *Glow*, *Aura*, and *Arcade* modes), built-in 1-click updates with native Windows notifications, and selectable graphics backend (OpenGL, Ultra-light CPU, Vulkan, DX12).

### Vortex Tempest Edition (`desktop/` · `--features tempest`)
Same ultra-light native Rust audio engine, with a completely redesigned visual identity and its own dedicated installer & updater:

- Modernized UI powered by **Outfit** typography, refreshed HD branding, and custom Tempest visual styles & themes.
- Redesigned Home, Search, Library, Artist, Album, Queue, Context Menus, and Settings pages.
- Installs directly over Vortex Classic while preserving 100% of your profiles, likes, playlists, and settings.
- Independent auto-updater: Classic updates only from Classic installers, and Tempest updates only from Tempest installers (both verified via SHA-256).

### Android (`mobile/`)
Written from scratch in Kotlin, Jetpack Compose, and AndroidX Media3 (`ExoPlayer`).

- Gapless background playback with lock screen, notification, and Bluetooth controls (keeps playing even after swiping away from recent apps, plus offline song & playlist downloads).
- Independent profiles on startup with artist avatar picker (per-profile playlists, likes, history, stats, and 20 color themes).
- Fast search across YouTube Music, SoundCloud, and local device music (`MediaStore`), plus full artist pages with complete discographies (>100 tracks), in-artist filter, and similar artists.
- Fast Spotify playlist imports up to 2,000 tracks (also via *Share → Vortex* inside the Spotify app) and YouTube playlists.
- Synced lyrics with tap-to-seek, native 5-band equalizer, speed/pitch controls, and sleep timer.
- `vortex://share` links compatible with the Windows app, built-in updater, and instant push update notifications.

## Repository layout

```text
Vortex/
├── desktop/    # Windows desktop app in Rust + native installer
├── mobile/     # Android app in Kotlin + Jetpack Compose
├── docs/       # Website (GitHub Pages, EN / ES)
└── assets/     # App icon and screenshots
```

## Building from source

### Windows (`desktop/`)
Requires Rust (MSVC toolchain) and the Windows SDK (`rc.exe`):

```bash
cd desktop
cargo build --release                     # Vortex Classic
cargo build --release --features tempest  # Vortex Tempest Edition
```

Output binary: `desktop/target/release/vortex.exe`.

### Vortex Tempest Edition (`desktop/` · `--features tempest`)
Same ultra-light native Rust audio engine, with a completely redesigned visual identity and its own dedicated installer & updater:

- Modernized UI powered by **Outfit** typography, refreshed HD branding, and custom Tempest visual styles & themes.
- Redesigned Home, Search, Library, Artist, Album, Queue, Context Menus, and Settings pages.
- Installs directly over Vortex Classic while preserving 100% of your profiles, likes, playlists, and settings.
- Independent auto-updater: Classic updates only from Classic installers, and Tempest updates only from Tempest installers (both verified via SHA-256).

### Android (`mobile/`)
Requires JDK 17/21 and Android SDK 35:

```bash
cd mobile
gradle assembleRelease
```

Output APK: `mobile/app/build/outputs/apk/release/`.

## Support & community

Need help, want to report a bug, or share suggestions? Join the official Discord server: [discord.gg/WrN2kkUgRm](https://discord.gg/WrN2kkUgRm).

## Credits and license

Created by **sasukelol21**.

Both Desktop (`desktop/`) and Android (`mobile/`) are written from scratch and distributed as **Source-Available — All Rights Reserved** (see [LICENSE](LICENSE)): the source code is public for transparency and personal builds, while redistribution, cloning, app-store publishing, or commercial use are not permitted without prior written permission.

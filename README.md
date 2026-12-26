<p align="center">
  <img src="assets/vortex-icon.png" alt="Vortex" width="96" />
</p>

<h1 align="center">Vortex</h1>

<p align="center">
  Native music player for Windows and Android, built with Rust and Kotlin.<br />
  <a href="https://sasukelol21.github.io/Vortex/">Website</a> ·
  <a href="https://github.com/sasukelol21/Vortex/releases">Downloads</a> ·
  <strong>English</strong> · <a href="README.es.md">Español</a>
</p>

---

## Download

Installers are available under [Releases](https://github.com/sasukelol21/Vortex/releases):

- **Windows (64-bit):** `Vortex-Setup-1.2.0.exe`
- **Android (8.0+):** `Vortex-Mobile-1.1.0.apk`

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

- Direct search and playback from YouTube Music, SoundCloud, and local folders.
- Independent profiles on startup (each profile has its own SQLite library, playlists, likes, history, stats, theme, home layout, and equalizer).
- Real-time 10-band equalizer, speed/pitch controls, reverb, spatial audio (4D/8D/16D), sleep timer, and track moments.
- Synced lyrics (LRCLIB and local `.lrc` files).
- Playlist imports from Spotify, YouTube, SoundCloud, and `.m3u8` / `.csv` / `.json` files.
- Native Windows SMTC support (works with Wallpaper Engine, media keys, and lock screen) plus a floating Notch / Dynamic Island mode.
- Multiple light and dark themes (including 9 purple shades), live Spanish/English switcher, 4 home layouts, built-in 1-click updates, and selectable graphics backend (OpenGL, Ultra-light CPU, Vulkan, DX12).

### Android (`mobile/`)
Written from scratch in Kotlin, Jetpack Compose, and AndroidX Media3 (`ExoPlayer`).

- Background playback with lock screen, notification, and Bluetooth controls (swiping the app away from recents stops playback cleanly).
- Independent profiles on startup with artist avatar picker (per-profile playlists, likes, history, stats, and theme).
- Song, artist, and album search across YouTube Music, SoundCloud, and local device music (`MediaStore`).
- Import playlists, albums, and tracks from Spotify (also via *Share → Vortex* inside the Spotify app) and YouTube.
- Synced lyrics with tap-to-seek, native 5-band equalizer, speed/pitch controls, and sleep timer.
- `vortex://share` links compatible with the Windows app and built-in update checker.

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
cargo build --release
```

Output binary: `desktop/target/release/vortex.exe`.

### Android (`mobile/`)
Requires JDK 17/21 and Android SDK 35:

```bash
cd mobile
gradle assembleRelease
```

Output APK: `mobile/app/build/outputs/apk/release/`.

## Credits and license

Created by **sasukelol21**.

Both Desktop (`desktop/`) and Android (`mobile/`) are written from scratch and distributed as **Source-Available — All Rights Reserved** (see [LICENSE](LICENSE)): the source code is public for transparency and personal builds, while redistribution, cloning, app-store publishing, or commercial use are not permitted without prior written permission.

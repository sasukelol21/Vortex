use std::borrow::Cow;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    Es,
    En,
}

impl Default for Language {
    fn default() -> Self {
        Self::Es
    }
}

static CURRENT_LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_language(lang: Language) {
    let v = match lang {
        Language::Es => 0,
        Language::En => 1,
    };
    CURRENT_LANG.store(v, Ordering::Relaxed);
}

pub fn current_language() -> Language {
    if CURRENT_LANG.load(Ordering::Relaxed) == 1 {
        Language::En
    } else {
        Language::Es
    }
}

/// Fast zero-copy translation when Spanish is active; translates exact UI strings & dynamic patterns in English.
pub fn t<'a>(input: &'a str) -> Cow<'a, str> {
    if current_language() == Language::Es {
        return Cow::Borrowed(input);
    }
    if let Some(hit) = lookup_exact(input) {
        return Cow::Borrowed(hit);
    }
    if let Some(dyn_tr) = translate_dynamic(input) {
        return Cow::Owned(dyn_tr);
    }
    Cow::Borrowed(input)
}

fn translate_dynamic(s: &str) -> Option<String> {
    if let Some(rest) = s.strip_prefix("Perfil activo: ") {
        return Some(format!("Active profile: {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Mix de ") {
        return Some(format!("{rest} Mix"));
    }
    if let Some(rest) = s.strip_suffix(" canciones") {
        return Some(format!("{rest} songs"));
    }
    if let Some(rest) = s.strip_suffix(" canción") {
        return Some(format!("{rest} song"));
    }
    if let Some(rest) = s.strip_suffix(" pistas") {
        return Some(format!("{rest} tracks"));
    }
    if let Some(rest) = s.strip_suffix(" pista") {
        return Some(format!("{rest} track"));
    }
    if let Some(rest) = s.strip_prefix("Todos los resultados para ") {
        return Some(format!("All results for {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Más como ") {
        return Some(format!("More like {rest}"));
    }
    if let Some(rest) = s.strip_prefix("Colección morada") {
        return Some(format!("Purple collection{rest}").replace("tonos", "shades"));
    }
    None
}

fn lookup_exact(s: &str) -> Option<&'static str> {
    Some(match s {
        // Navigation & Search
        "Inicio" => "Home",
        "Biblioteca" => "Library",
        "Estadísticas" => "Stats",
        "Ecualizador" => "Equalizer",
        "Atrás" => "Back",
        "Buscar" => "Search",
        "Busca canciones, artistas o pega un enlace" => "Search songs, artists, or paste a link",
        "Buscar ajustes" => "Search settings",
        "Buscar en esta playlist" => "Search in this playlist",
        "Buscar en tu biblioteca…" => "Search your library…",
        "Todo" => "All",
        "Canciones" => "Songs",
        "Artistas" => "Artists",
        "Álbumes" => "Albums",
        "Playlists" => "Playlists",
        "Local" => "Local",
        "Me gusta" => "Liked",
        "Carpetas" => "Folders",
        "Acciones" => "Actions",
        "Mejor resultado" => "Top result",
        "Recientes" => "Recent",
        "Búsquedas recientes" => "Recent searches",
        "Sin resultados" => "No results",
        "Buscando…" => "Searching…",
        "Abrir" => "Open",
        "Reproducir" => "Play",
        "Reproducir todo" => "Play all",
        "Aleatorio" => "Shuffle",
        "Cola" => "Queue",
        "Limpiar" => "Clear",
        "Cerrar" => "Close",
        "Cancelar" => "Cancel",
        "Guardar" => "Save",
        "Crear" => "Create",
        "Eliminar" => "Delete",
        "Listo" => "Done",
        "Activado" => "On",
        "Desactivado" => "Off",
        "Activo" => "Active",
        "Pausado" => "Paused",
        "Normal" => "Normal",
        "Oscuro" => "Dark",
        "Claro" => "Light",
        "Automático" => "Auto",
        "Auto" => "Auto",
        "Siempre" => "Always",
        "No" => "Off",

        // Profile Picker
        "¿Quién está escuchando?" => "Who's listening?",
        "Elige un perfil para escuchar música" => "Choose a profile to listen to music",
        "Crea tu primer perfil para empezar a escuchar" => "Create your first profile to start listening",
        "Escuchando ahora" => "Listening now",
        "Listo para escuchar" => "Ready to listen",
        "Nuevo perfil" => "New profile",
        "Editar perfil" => "Edit profile",
        "Editar" => "Edit",
        "Guardar cambios" => "Save changes",
        "Foto de cantante (opcional)" => "Artist photo (optional)",
        "Buscar cantante (ej. Ado, The Weeknd)…" => "Search artist (e.g. Ado, The Weeknd)…",
        "Quitar foto" => "Remove photo",
        "Cada perfil guarda su biblioteca, playlists, tema y ecualizador" => "Each profile saves its own library, playlists, theme, and equalizer",
        "Empieza con algunas favoritas" => "Start with a few favorites",
        "Gestionar perfiles" => "Manage profiles",
        "Nombre del perfil…" => "Profile name…",
        "Cada perfil guarda su propio tema, diseño y ecualizador" => "Each profile saves its own theme, layout, and equalizer",
        "Crear y entrar" => "Create & enter",
        "Cambiar perfil" => "Switch profile",
        "Elegir perfil al abrir Vortex" => "Choose profile on launch",
        "Muestra la pantalla de selección y creación de perfiles antes de entrar" => "Shows the profile picker and creator before entering",
        "Cada perfil guarda su propio tema, diseño de inicio y ecualizador" => "Each profile keeps its own theme, home layout, and EQ",

        // Home
        "Algo nuevo" => "Something new",
        "Para ti" => "For you",
        "Elegidas según lo que escuchas y te gusta" => "Picked based on what you listen to and like",
        "Canciones para ti" => "Songs for you",
        "Escuchado recientemente" => "Recently played",
        "Clásico" => "Classic",
        "Bento" => "Bento",
        "Editorial" => "Editorial",
        "Compacto" => "Compact",
        "Diseño de inicio" => "Home layout",
        "Destacado ahora" => "Featured now",
        "Tu música" => "Your music",

        // Library & Modals
        "Nueva playlist" => "New playlist",
        "Nombre de la playlist…" => "Playlist name…",
        "Importar" => "Import",
        "Importar playlist" => "Import playlist",
        "Enlace" => "Link",
        "Me gusta de SoundCloud" => "SoundCloud likes",
        "Archivo" => "File",
        "Leer" => "Read",
        "Importando…" => "Importing…",
        "Añadir carpeta local" => "Add local folder",
        "Añadir carpeta" => "Add folder",
        "Añadir a la cola" => "Add to queue",
        "Pega un enlace de Spotify, YouTube Music, SoundCloud…" => "Paste a Spotify, YouTube Music, or SoundCloud link…",
        "Pega un perfil de SoundCloud (ej. soundcloud.com/usuario)…" => "Paste a SoundCloud profile (e.g. soundcloud.com/user)…",
        "Elegir archivo (.m3u8, .csv, .xspf, .json)" => "Choose file (.m3u8, .csv, .xspf, .json)",
        "Importa listas guardadas en tu PC (M3U, M3U8, CSV, XSPF, JSON o TXT)." => "Import playlists saved on your PC (M3U, M3U8, CSV, XSPF, JSON, or TXT).",

        // Artist, Album, Stats & Lyrics
        "Canciones populares" => "Popular songs",
        "Letras sincronizadas" => "Synced lyrics",
        "Ecualizador de 10 bandas" => "10-band equalizer",
        "Tus playlists" => "Your playlists",
        "Buscar y enlaces" => "Search & links",
        "Bienvenido a Vortex" => "Welcome to Vortex",
        "Canciones que te gustan" => "Liked songs",
        "Álbumes y sencillos" => "Albums & singles",
        "Artistas similares" => "Similar artists",
        "Mostrar todo" => "Show all",
        "Mostrar menos" => "Show less",
        "Tiempo escuchado" => "Time listened",
        "Reproducciones" => "Plays",
        "Artistas más escuchados" => "Top artists",
        "Canciones más escuchadas" => "Top songs",
        "Letras" => "Lyrics",
        "Sin letras disponibles" => "No lyrics available",
        "Buscando letras…" => "Searching lyrics…",
        "Recargar letras" => "Reload lyrics",

        // Sound Popover & DSP
        "Sonido" => "Sound",
        "Velocidad" => "Speed",
        "Espacio" => "Space",
        "Temporizador" => "Sleep timer",
        "Momentos" => "Moments",
        "Ganancia automática" => "Auto gain",
        "Comparar" => "Compare",
        "Plano" => "Flat",
        "Refuerzo de graves" => "Bass boost",
        "Menos graves" => "Less bass",
        "Voces" => "Vocals",
        "Refuerzo de agudos" => "Treble boost",
        "Sonoridad" => "Loudness",
        "Electrónica" => "Electronic",
        "Acústica" => "Acoustic",
        "Noche" => "Late night",
        "+ Guardar como preajuste" => "+ Save as preset",
        "Recordar para esta pista" => "Remember for this track",
        "Recordar para este artista" => "Remember for this artist",
        "Velocidad y tono" => "Speed & pitch",
        "Vincular tono" => "Link pitch",
        "Mantener velocidad entre canciones" => "Keep speed across tracks",
        "Reverberación" => "Reverb",
        "Sonido en movimiento" => "Moving sound",
        "Lento" => "Slow",
        "Medio" => "Medium",
        "Rápido" => "Fast",
        "Fin de la canción" => "End of track",
        "Fin de la cola" => "End of queue",
        "Cancelar temporizador" => "Cancel timer",
        "Guardar momento actual" => "Save current moment",
        "Añadir momento" => "Add moment",

        // Track Context Menu
        "Reproducir siguiente" => "Play next",
        "Iniciar radio" => "Start radio",
        "Guardar en Me gusta" => "Save to Liked",
        "Quitar de Me gusta" => "Remove from Liked",
        "Añadir a playlist" => "Add to playlist",
        "Ir al artista" => "Go to artist",
        "Ver letras" => "View lyrics",
        "Compartir" => "Share",
        "Nota personal" => "Personal note",
        "Recortar inicio y final" => "Trim start & end",
        "No me gusta" => "Dislike",
        "Quitar de la playlist" => "Remove from playlist",
        "Guardar en archivo" => "Save to file",
        "Elegir otra fuente" => "Choose another source",

        // Settings Sidebar & Headings
        "Idioma" => "Language",
        "Menús, botones y mensajes" => "Menus, buttons, and messages",
        "Inicio y ventana" => "Startup & window",
        "Perfiles y comportamiento de la ventana sin bordes al abrir Vortex" => "Profiles and frameless window behavior on launch",
        "Actualizaciones" => "Updates",
        "Versión instalada de Vortex" => "Installed Vortex version",
        "Al día" => "Up to date",
        "Música" => "Music",
        "Reproducción" => "Playback",
        "Entre canciones" => "Between songs",
        "Sonido espacial" => "Spatial audio",
        "Apariencia" => "Appearance",
        "Tema" => "Theme",
        "Tema y apariencia" => "Theme & appearance",
        "Fuentes" => "Fonts",
        "Fondo" => "Background",
        "Reproductor" => "Player",
        "Movimiento" => "Motion",
        "Notch" => "Notch",
        "Atajos" => "Shortcuts",
        "Servicios" => "Services",
        "Aplicación" => "Application",
        "Privacidad" => "Privacy",
        "Almacenamiento" => "Storage",
        "Red" => "Network",
        "Herramientas" => "Tools",
        "Acerca de Vortex" => "About Vortex",

        // Settings Details
        "Recordar última pantalla" => "Remember last screen",
        "Conserva tus preferencias de biblioteca y tema al volver a abrir" => "Keeps your library and theme preferences on restart",
        "Abrir ventana maximizada" => "Launch maximized",
        "Arranca Vortex ocupando toda la pantalla" => "Starts Vortex filling the whole screen",
        "Calidad de audio en streaming" => "Streaming audio quality",
        "Alta (AAC/Opus)" => "High (AAC/Opus)",
        "Equilibrada" => "Balanced",
        "Ahorro de datos" => "Data saver",
        "Velocidad de reproducción" => "Playback speed",
        "Ajusta el ritmo en tiempo real" => "Adjust playback rate in real time",
        "Modo aleatorio" => "Shuffle mode",
        "Mezcla el orden de la cola" => "Shuffles queue order",
        "Repetición" => "Repeat",
        "Repetir lista" => "Repeat all",
        "Repetir canción" => "Repeat one",
        "Fundido entre canciones" => "Crossfade",
        "Normalizar volumen" => "Normalize volume",
        "Claro y oscuro" => "Light & dark",
        "Cambia entre apariencia nocturna y clara en cualquier tema" => "Switch between dark and light appearance on any theme",
        "Aurora animada de fondo" => "Animated aurora background",
        "Desactívala para un fondo estático de consumo mínimo" => "Turn off for a minimal-usage static background",
        "Tinte dinámico de portada" => "Dynamic cover tint",
        "Adapta suavemente el color de la aurora y la barra a la portada actual" => "Smoothly adapts aurora and bar colors to the current cover",
        "FPS del fondo (Aurora)" => "Background FPS (Aurora)",
        "Motor gráfico (consumo de RAM)" => "Graphics backend (RAM usage)",
        "Reducir movimiento" => "Reduce motion",
        "Desactiva transiciones suaves entre pantallas y el movimiento continuo de la aurora" => "Disables smooth screen transitions and continuous aurora motion",
        "Mostrar Notch" => "Show Notch",
        "Expandir isla" => "Expand island",
        "Al pasar" => "On hover",
        "Al pulsar" => "On click",
        "Posición superior" => "Top position",
        "Izquierda" => "Left",
        "Centro" => "Center",
        "Derecha" => "Right",
        "Separación superior" => "Top offset",
        "Siempre visible encima" => "Always on top",
        "Mostrar letras en el Notch" => "Show lyrics in Notch",
        "Pausar registro de historial y estadísticas" => "Pause history & stats tracking",
        "Modo sin conexión" => "Offline mode",
        "Caché de audio local" => "Local audio cache",
        "Limpiar caché" => "Clear cache",
        "Descargar / actualizar yt-dlp" => "Download / update yt-dlp",
        "Activo y conectado" => "Active & connected",
        "Instalado y listo" => "Installed & ready",
        "Integrado (Symphonia nativo)" => "Built-in (Native Symphonia)",
        "Motor Vortex Core (Rust integrado)" => "Vortex Core engine (Built-in Rust)",
        "Decodificador de audio (Symphonia)" => "Audio decoder (Symphonia)",
        "yt-dlp (respaldo opcional de enlaces)" => "yt-dlp (optional link fallback)",
        "Estado de Vortex Core y utilidades de audio locales" => "Vortex Core status and local audio utilities",
        "Licencia y autoría" => "License & authorship",
        "Copyright (C) 2026 sasukelol21 · Todos los derechos reservados (Source-Available)." => "Copyright (C) 2026 sasukelol21 · All rights reserved (Source-Available).",
        "Código visible públicamente para transparencia y uso personal. Sin redistribución ni uso comercial sin permiso." => "Source code visible publicly for transparency and personal use. No redistribution or commercial use without permission.",
        "Creado por sasukelol21" => "Created by sasukelol21",
        "Reproductor de música de escritorio 100 % Rust nativo" => "Native Rust desktop music player",
        "Windows Media Session (SMTC) activo" => "Windows Media Session (SMTC) active",
        "Publica título, artista, portada y progreso en vivo al sistema de Windows para Wallpaper Engine (fondos reactivos y letras), la pantalla de bloqueo y las teclas multimedia." => "Publishes title, artist, artwork, and live timeline to Windows for Wallpaper Engine (reactive wallpapers & lyrics), lock screen, and media keys.",
        "Barra completa interactiva (Scrubber)" => "Full-width interactive scrubber",
        "Ajustes: Ecualizador" => "Settings: Equalizer",
        "Ajustes: Temas y colores" => "Settings: Themes & colors",
        "Enter abrir" => "Enter open",
        "Tab siguiente filtro" => "Tab next filter",
        "Esc cerrar" => "Esc close",

        // Theme Names
        "Violeta" => "Violet",
        "Terciopelo" => "Velvet",
        "Lavanda" => "Lavender",
        "Orquídea" => "Orchid",
        "Ciruela" => "Plum",
        "Nebulosa" => "Nebula",
        "Lila" => "Lilac",
        "Amatista" => "Amethyst",
        "Obsidiana" => "Obsidian",
        _ => return None,
    })
}

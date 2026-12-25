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

        // Complete UI, Settings, Popovers & Placeholders
        "En este equipo" => "On this device",
        "Crear playlist" => "Create playlist",
        "+ Crear playlist" => "+ Create playlist",
        "+Lista" => "+List",
        "1.00× (Normal)" => "1.00× (Normal)",
        "A continuación" => "Up next",
        "Álbum" => "Album",
        "Añade carpetas de música para ver tus álbumes en cuadrícula." => "Add music folders to see your albums in a grid.",
        "Añade tus carpetas de música, busca canciones en YouTube y SoundCloud o pega cualquier enlace arriba." => "Add your music folders, search songs on YouTube and SoundCloud, or paste any link above.",
        "añadir a la cola" => "add to queue",
        "Añadir carpeta de música" => "Add music folder",
        "abrir" => "open",
        "siguiente filtro" => "next filter",
        "cerrar" => "close",
        "Abrir enlace" => "Open link",
        "Abrir espectro" => "Open spectrum",
        "Al terminar la cola" => "End of queue",
        "Al terminar la pista" => "End of track",
        "Alineación horizontal en el borde superior del monitor" => "Horizontal alignment along the top edge of the monitor",
        "Animaciones de cambio de pestaña, carrusel con inercia y aurora" => "Tab transition animations, inertial carousel, and aurora",
        "Artistas, álbumes y playlists" => "Artists, albums & playlists",
        "Aurora en GPU, FPS del fondo, tinte de portada y motor gráfico de bajo consumo" => "GPU aurora, background FPS, cover tint, and low-RAM graphics backend",
        "Buscando en YouTube Music y SoundCloud…" => "Searching YouTube Music & SoundCloud…",
        "Buscando letra sincronizada…" => "Searching synced lyrics…",
        "Buscar en este mix" => "Search in this mix",
        "Buscar en tu biblioteca" => "Search your library",
        "Buscar letras automáticamente" => "Auto-fetch lyrics",
        "Buscar o pegar enlace" => "Search or paste link",
        "Buscar una playlist" => "Search a playlist",
        "Cómo abrir los controles completos, letras y cola" => "How to expand full controls, lyrics, and queue",
        "Caché local de canciones reproducidas y portadas" => "Local cache of played songs and covers",
        "Calidad, velocidad, repetición y cola" => "Quality, speed, repeat, and queue",
        "Cantidad de reverberación" => "Reverb amount",
        "Carga la letra sincronizada al empezar cada canción" => "Loads synced lyrics automatically when a song starts",
        "Cargando discografía y canciones populares desde YouTube Music…" => "Loading discography and top tracks from YouTube Music…",
        "Cargando pistas del álbum…" => "Loading album tracks…",
        "Catálogo y reproducción directa sin inicio de sesión" => "Direct catalog & playback without sign-in",
        "Cercanos a su sonido" => "Similar sound",
        "Cola de reproducción" => "Playback queue",
        "Colección morada (9 tonos)" => "Purple collection (9 shades)",
        "Color de acento personalizado" => "Custom accent color",
        "Colores de la app, claro u oscuro y 7 variaciones de morado" => "App colors, light or dark mode, and purple variations",
        "Combina cualquier tema con tu color de acento favorito en toda la app" => "Pair any theme with your favorite accent color across the app",
        "Compilación nativa 100 % Rust con motor Vortex Core integrado y soporte AAC/Opus/FLAC/MP3." => "Native 100% Rust build with built-in Vortex Core and AAC/Opus/FLAC/MP3 support.",
        "Comportamiento al terminar la canción o cola" => "Behavior when a song or queue ends",
        "Controla la fluidez del fondo animado frente al uso de CPU/GPU (las animaciones de menús y scroll siempre van a 60 FPS)" => "Controls animated background smoothness vs CPU/GPU usage (menus and scrolling always run at 60 FPS)",
        "Controla tu historial local y registro de estadísticas" => "Control your local history and stats tracking",
        "Crea tu primera playlist arriba." => "Create your first playlist above.",
        "Cuando está activado, tus reproducciones no se guardan en Estadísticas" => "When enabled, plays are not recorded in Stats",
        "De tus Me gusta y playlists" => "From your likes and playlists",
        "Del tema" => "From theme",
        "Descubrimientos y recientes" => "Discoveries & recent",
        "Diez bandas DSP biquad nativas en Rust sobre espectro en vivo" => "Ten native Rust biquad DSP bands over a live spectrum",
        "Diseño de la pantalla principal" => "Home screen layout",
        "Distancia desde el borde superior de la pantalla" => "Distance from the top edge of the screen",
        "Ecualizador biquad de 10 bandas en Rust en tiempo real" => "Real-time 10-band Rust biquad equalizer",
        "El volumen bajará suavemente durante los últimos 30 segundos antes de pausar." => "Volume fades out smoothly during the last 30 seconds before pausing.",
        "Explora tu colección" => "Explore your collection",
        "Final (s)" => "End (s)",
        "Fondo y rendimiento" => "Background & performance",
        "Funciona mucho mejor con auriculares." => "Works best with headphones.",
        "Fundido cruzado y nivelación de volumen entre pistas" => "Crossfade and volume leveling between tracks",
        "Guarda tus partes favoritas de esta canción para saltar a ellas con un clic." => "Save your favorite parts of this song to jump straight to them.",
        "Guardar como preajuste" => "Save as preset",
        "Importar enlace" => "Import link",
        "Incrustada directamente en Vortex con respaldo automático a Yu Gothic para japonés y CJK." => "Embedded directly in Vortex with automatic Yu Gothic fallback for Japanese and CJK.",
        "Iniciar" => "Start",
        "Inicio (s)" => "Start (s)",
        "Inicio · Compacto" => "Home · Compact",
        "Inicio · Editorial" => "Home · Editorial",
        "Inicio · Mosaico" => "Home · Bento",
        "Isla compacta con portada, ondas en directo y controles al expandir" => "Compact island with artwork, live waveform, and expanded controls",
        "Isla flotante nativa en el borde superior de tu pantalla" => "Native floating island along the top edge of your screen",
        "Isla inferior interactiva e integración con Windows Media (SMTC)" => "Interactive bottom bar and Windows Media (SMTC) integration",
        "La cola está vacía." => "Queue is empty.",
        "Las canciones reproducidas se guardan temporalmente para arrancar al instante la próxima vez." => "Played songs are cached locally for instant playback next time.",
        "Letras sincronizadas en tiempo real (LRCLIB y archivos .lrc locales)" => "Real-time synced lyrics (LRCLIB and local .lrc files)",
        "Mantiene la Dynamic Island sobre el resto de ventanas" => "Keeps the Dynamic Island above other windows",
        "Mantiene un nivel de sonoridad uniforme entre canciones distintas" => "Maintains consistent loudness across different songs",
        "Minutos" => "Minutes",
        "Modo invitado nativo en Rust activo" => "Native Rust guest mode active",
        "Vortex consulta YouTube Music directamente mediante Innertube con cliente invitado, decodificación DASH/AAC automática y respaldo a SoundCloud." => "Vortex queries YouTube Music directly via Innertube guest client, with native DASH/AAC decoding and SoundCloud fallback.",
        "Modo sin conexión y comportamiento en red" => "Offline mode and network behavior",
        "Navega más rápido por Vortex" => "Navigate Vortex faster",
        "No has añadido carpetas locales todavía." => "You haven't added any local folders yet.",
        "No hay canciones locales todavía. Pulsa «Añadir carpeta» para escanear tu música." => "No local songs yet. Click \"Add folder\" to scan your music.",
        "No hay más canciones en cola." => "No more songs in queue.",
        "No se encontraron canciones para este artista." => "No songs found for this artist.",
        "Nombre de nueva playlist…" => "New playlist name…",
        "Nombre de la playlist…" => "Playlist name…",
        "Nombre del preajuste…" => "Preset name…",
        "Escribe una nota para esta canción…" => "Write a note for this song…",
        "Nota de la canción" => "Song note",
        "Notch (Dynamic Island)" => "Notch (Dynamic Island)",
        "Oculto en recomendaciones" => "Hidden in recommendations",
        "Otros estilos" => "Other styles",
        "Para al acabar la cola" => "Stops at end of queue",
        "Pega un enlace de YouTube, SoundCloud, Spotify, Apple Music, Deezer o TikTok…" => "Paste a YouTube, SoundCloud, Spotify, Apple Music, Deezer, or TikTok link…",
        "Perfiles de escena sonora y amplitud estéreo" => "Soundstage profiles and stereo width",
        "Permite ver la letra sincronizada dentro de la isla expandida" => "Allows viewing synced lyrics inside the expanded island",
        "Personalizado" => "Custom",
        "Preajustes" => "Presets",
        "Preajustes rápidos" => "Quick presets",
        "Radio" => "Radio",
        "Recargar letra" => "Reload lyrics",
        "Reproduce únicamente tu biblioteca local y canciones ya cacheadas" => "Plays only your local library and already-cached songs",
        "Reproduce una canción para marcar momentos en ella." => "Play a song to bookmark moments in it.",
        "Reproducir ahora" => "Play now",
        "Reproductor de música de escritorio 100 % Rust nativo (iced GPU + rodio/symphonia + Vortex Core)" => "Native 100% Rust desktop music player (iced GPU + rodio/symphonia + Vortex Core)",
        "Restablecer" => "Reset",
        "Tamaño de texto en Letras" => "Lyrics text size",
        "También puedes cambiarlo en vivo desde la esquina superior derecha de Inicio" => "You can also switch it live from the top-right corner of Home",
        "Temas clásicos" => "Classic themes",
        "Temas morados" => "Purple themes",
        "Tipografía geométrica moderna integrada con soporte multilingüe" => "Built-in modern geometric typeface with multilingual support",
        "Todavía no tienes canciones en Me gusta." => "You don't have any liked songs yet.",
        "Tono" => "Pitch",
        "Tu música en aleatorio" => "Your music on shuffle",
        "Tu música lista para sonar" => "Your music ready to play",
        "Un aspecto listo para usar en toda la aplicación" => "A ready-to-use look across the entire app",
        "Variaciones de morado" => "Purple variations",
        "Velocidad de giro" => "Rotation speed",
        "Velocidad y tono" => "Speed & pitch",
        "Volver" => "Back",
        "Buscar actualizaciones" => "Check for updates",
        "Comprobando…" => "Checking…",
        "Descargando actualización…" => "Downloading update…",
        "Actualizar ahora" => "Update now",
        "Nueva versión disponible" => "New version available",
        "Tu versión está al día" => "You're up to date",
        "Se descargará el instalador, se actualizará Vortex sin perder tus perfiles ni playlists y se reabrirá automáticamente." => "The installer will download, update Vortex while keeping your profiles and playlists, and relaunch automatically.",
        "Estado del motor y herramientas" => "Engine & tools status",
        "Esta playlist está vacía." => "This playlist is empty.",
        "Esta playlist está vacía. Busca canciones y pulsa «+Lista» para añadirlas." => "This playlist is empty. Search songs and click \"+List\" to add them.",
        "Selecciona una playlist a la izquierda." => "Select a playlist on the left.",
        "Escucha canciones al menos 30 s o hasta el final para ver tu top aquí." => "Listen to songs for at least 30s or to the end to see your top list here.",
        "Sin datos de artistas todavía." => "No artist stats yet.",
        "Escribe para buscar canciones, artistas, álbumes o pega un enlace…" => "Type to search songs, artists, albums, or paste a link…",
        "Oscuro" => "Dark",
        "Claro" => "Light",
        _ => return None,
    })
}

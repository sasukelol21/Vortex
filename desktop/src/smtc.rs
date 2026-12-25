use std::collections::VecDeque;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtcAction {
    Play,
    Pause,
    Next,
    Previous,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtcMetadata {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover_url: Option<String>,
}

enum SmtcCmd {
    Metadata(SmtcMetadata),
    Status { playing: bool, has_track: bool },
    Timeline { position_ms: u64, duration_ms: u64 },
}

pub struct SmtcController {
    tx: mpsc::Sender<SmtcCmd>,
    actions: Arc<Mutex<VecDeque<SmtcAction>>>,
    last_meta_id: Option<String>,
    last_playing: Option<bool>,
    last_timeline_ms: u64,
    last_duration_ms: u64,
}

impl SmtcController {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel::<SmtcCmd>();
        let actions = Arc::new(Mutex::new(VecDeque::new()));

        #[cfg(windows)]
        {
            let actions_bg = actions.clone();
            thread::spawn(move || {
                run_win_smtc_thread(rx, actions_bg);
            });
        }

        #[cfg(not(windows))]
        {
            let _ = rx;
        }

        Self {
            tx,
            actions,
            last_meta_id: None,
            last_playing: None,
            last_timeline_ms: 0,
            last_duration_ms: 0,
        }
    }

    pub fn update_track(&mut self, meta: Option<SmtcMetadata>, playing: bool, position_ms: u64, duration_ms: u64) {
        match meta {
            Some(m) => {
                if self.last_meta_id.as_deref() != Some(m.track_id.as_str()) {
                    self.last_meta_id = Some(m.track_id.clone());
                    self.last_playing = None;
                    self.last_timeline_ms = u64::MAX;
                    let _ = self.tx.send(SmtcCmd::Metadata(m));
                }
                if self.last_playing != Some(playing) {
                    self.last_playing = Some(playing);
                    self.last_timeline_ms = u64::MAX;
                    let _ = self.tx.send(SmtcCmd::Status {
                        playing,
                        has_track: true,
                    });
                }
                // Sync timeline on track change, duration change, seek (> 1.5s jump), or every ~4s
                // so Wallpaper Engine lyrics & Windows 11 media flyout stay locked to the millisecond!
                let pos_diff = position_ms.abs_diff(self.last_timeline_ms);
                if duration_ms > 0 && (duration_ms != self.last_duration_ms || pos_diff >= 1500) {
                    self.last_timeline_ms = position_ms;
                    self.last_duration_ms = duration_ms;
                    let _ = self.tx.send(SmtcCmd::Timeline {
                        position_ms,
                        duration_ms,
                    });
                }
            }
            None => {
                if self.last_meta_id.is_some() || self.last_playing.is_some() {
                    self.last_meta_id = None;
                    self.last_playing = None;
                    self.last_duration_ms = 0;
                    let _ = self.tx.send(SmtcCmd::Status {
                        playing: false,
                        has_track: false,
                    });
                }
            }
        }
    }

    pub fn drain_actions(&self) -> Vec<SmtcAction> {
        let mut out = Vec::new();
        if let Ok(mut q) = self.actions.lock() {
            while let Some(a) = q.pop_front() {
                out.push(a);
            }
        }
        out
    }
}

#[cfg(windows)]
fn run_win_smtc_thread(rx: mpsc::Receiver<SmtcCmd>, actions: Arc<Mutex<VecDeque<SmtcAction>>>) {
    use std::time::Duration;
    use windows::core::{w, HSTRING};
    use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
    use windows::Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    };
    use windows::Storage::Streams::RandomAccessStreamReference;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::WinRT::{
        ISystemMediaTransportControlsInterop, RoInitialize, RO_INIT_SINGLETHREADED,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, PeekMessageW, RegisterClassW,
        TranslateMessage, MSG, PM_REMOVE, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
    };

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    unsafe {
        let _ = RoInitialize(RO_INIT_SINGLETHREADED);

        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("VortexSmtcHiddenWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        // Must be a real (unshown) top-level HWND (HWND(0)), NOT HWND_MESSAGE,
        // otherwise ISystemMediaTransportControlsInterop::GetForWindow fails or
        // Windows 11 Media Flyout & Wallpaper Engine cannot see the media session!
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("Vortex"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND(0),
            None,
            hinstance,
            None,
        );
        if hwnd.0 == 0 {
            return;
        }

        let Ok(interop) =
            windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
        else {
            return;
        };

        let Ok(smtc) = interop.GetForWindow::<_, SystemMediaTransportControls>(hwnd) else {
            return;
        };

        let _ = smtc.SetIsEnabled(true);
        let _ = smtc.SetIsPlayEnabled(true);
        let _ = smtc.SetIsPauseEnabled(true);
        let _ = smtc.SetIsNextEnabled(true);
        let _ = smtc.SetIsPreviousEnabled(true);
        let _ = smtc.SetIsStopEnabled(true);
        let _ = smtc.SetPlaybackStatus(MediaPlaybackStatus::Stopped);

        let actions_cb = actions.clone();
        let handler = TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_sender, args| {
            if let Some(args) = args.as_ref() {
                if let Ok(btn) = args.Button() {
                    let act = match btn {
                        SystemMediaTransportControlsButton::Play => Some(SmtcAction::Play),
                        SystemMediaTransportControlsButton::Pause => Some(SmtcAction::Pause),
                        SystemMediaTransportControlsButton::Next => Some(SmtcAction::Next),
                        SystemMediaTransportControlsButton::Previous => Some(SmtcAction::Previous),
                        SystemMediaTransportControlsButton::Stop => Some(SmtcAction::Stop),
                        _ => None,
                    };
                    if let Some(a) = act {
                        if let Ok(mut q) = actions_cb.lock() {
                            q.push_back(a);
                        }
                    }
                }
            }
            Ok(())
        });
        let _token = smtc.ButtonPressed(&handler);

        // Win32 STA message pump + SMTC command loop
        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, HWND(0), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            loop {
                match rx.try_recv() {
                    Ok(SmtcCmd::Metadata(meta)) => {
                        if let Ok(updater) = smtc.DisplayUpdater() {
                            let _ = updater.ClearAll();
                            let _ = updater.SetType(MediaPlaybackType::Music);
                            if let Ok(music) = updater.MusicProperties() {
                                let _ = music.SetTitle(&HSTRING::from(&meta.title));
                                let _ = music.SetArtist(&HSTRING::from(&meta.artist));
                                if !meta.album.is_empty() {
                                    let _ = music.SetAlbumTitle(&HSTRING::from(&meta.album));
                                }
                            }
                            if let Some(url) = meta.cover_url.as_deref() {
                                if url.starts_with("https://") || url.starts_with("http://") {
                                    if let Ok(uri) = Uri::CreateUri(&HSTRING::from(url)) {
                                        if let Ok(thumb) =
                                            RandomAccessStreamReference::CreateFromUri(&uri)
                                        {
                                            let _ = updater.SetThumbnail(&thumb);
                                        }
                                    }
                                }
                            }
                            let _ = updater.Update();
                        }
                    }
                    Ok(SmtcCmd::Status { playing, has_track }) => {
                        let st = if !has_track {
                            MediaPlaybackStatus::Stopped
                        } else if playing {
                            MediaPlaybackStatus::Playing
                        } else {
                            MediaPlaybackStatus::Paused
                        };
                        let _ = smtc.SetPlaybackStatus(st);
                    }
                    Ok(SmtcCmd::Timeline {
                        position_ms,
                        duration_ms,
                    }) => {
                        if let Ok(tl) = SystemMediaTransportControlsTimelineProperties::new() {
                            // WinRT TimeSpan uses 100-nanosecond ticks (1 ms = 10_000 ticks)
                            let dur_ticks = (duration_ms as i64).saturating_mul(10_000);
                            let pos_ticks =
                                (position_ms.min(duration_ms) as i64).saturating_mul(10_000);
                            let _ = tl.SetStartTime(TimeSpan { Duration: 0 });
                            let _ = tl.SetMinSeekTime(TimeSpan { Duration: 0 });
                            let _ = tl.SetEndTime(TimeSpan { Duration: dur_ticks });
                            let _ = tl.SetMaxSeekTime(TimeSpan { Duration: dur_ticks });
                            let _ = tl.SetPosition(TimeSpan { Duration: pos_ticks });
                            let _ = smtc.UpdateTimelineProperties(&tl);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }

            thread::sleep(Duration::from_millis(40));
        }
    }
}

//! Lecture en cours via les controles multimedia de Windows (SMTC) : fonctionne sans compte developpeur, sans Premium et sans identifiants.
//! Il suffit d'ouvrir open.spotify.com ou deezer.com (ou l'appli Spotify / Deezer) et de lancer un titre : le navigateur publie
//! titre, artiste, pochette et etat de lecture a Windows, que le launcher relaie au mod. Les boutons precedent / pause / suivant
//! sont renvoyes au meme lecteur. Hors Windows : aucune session (le launcher retombe sur l'API Spotify / Deezer).

pub struct Now {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub pos: i64,
    pub dur: i64,
}

#[cfg(windows)]
mod imp {
    use super::Now;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::DataReader;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    fn init() {
        unsafe { let _ = RoInitialize(RO_INIT_MULTITHREADED); }
    }

    /// 2 = appli Spotify / Deezer, 1 = navigateur, 0 = autre (ignore).
    fn rank(id: &str) -> i32 {
        let l = id.to_lowercase();
        if l.contains("spotify") || l.contains("deezer") { 2 }
        else if ["chrome", "msedge", "edge", "firefox", "brave", "opera", "vivaldi", "arc", "zen", "browser"].iter().any(|b| l.contains(b)) { 1 }
        else { 0 }
    }

    fn best() -> windows::core::Result<Option<Session>> {
        init();
        let mgr = Manager::RequestAsync()?.join()?;
        let list = mgr.GetSessions()?;
        let mut best = None;
        let mut score = -1;
        for s in list {
            let id = s.SourceAppUserModelId()?.to_string();
            let r = rank(&id);
            let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|p| p == Status::Playing).unwrap_or(false);
            if r == 0 && !playing { continue; } // session inconnue (ex. Firefox, id opaque) : seulement si elle joue
            let sc = r + if playing { 10 } else { 0 };
            if sc > score { score = sc; best = Some(s); }
        }
        Ok(best)
    }

    pub fn now() -> Option<Now> {
        let s = best().ok()??;
        let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props.Title().ok()?.to_string();
        if title.trim().is_empty() { return None; }
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|p| p == Status::Playing).unwrap_or(false);
        let (mut pos, mut dur) = (0, 0);
        if let Ok(t) = s.GetTimelineProperties() {
            let tick = 10_000_000i64;
            let mut p = t.Position().map(|d| d.Duration).unwrap_or(0);
            dur = match (t.EndTime(), t.StartTime()) { (Ok(e), Ok(b)) => (e.Duration - b.Duration) / tick, _ => 0 };
            // Windows ne donne que la position au moment de LastUpdatedTime (publiee a chaque play / pause / seek, pas en continu) :
            // pendant la lecture on ajoute le temps ecoule depuis, sinon la barre repart d'une valeur perimee apres un « play ».
            if playing {
                if let Ok(lu) = t.LastUpdatedTime() {
                    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| (d.as_nanos() / 100) as i64).unwrap_or(0);
                    let now_ft = unix + 116_444_736_000_000_000i64; // 100 ns depuis 1601 (epoque FILETIME / WinRT)
                    let el = now_ft - lu.UniversalTime;
                    if el > 0 && el < 6 * 3600 * tick {
                        let rate = s.GetPlaybackInfo().and_then(|i| i.PlaybackRate()).and_then(|r| r.Value()).unwrap_or(1.0);
                        p += (el as f64 * if rate > 0.0 { rate } else { 1.0 }) as i64;
                    }
                }
            }
            pos = p / tick;
            if dur > 0 && pos > dur { pos = dur; }
        }
        Some(Now {
            app: s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default(),
            title,
            artist: props.Artist().map(|h| h.to_string()).unwrap_or_default(),
            album: props.AlbumTitle().map(|h| h.to_string()).unwrap_or_default(),
            playing,
            pos,
            dur: dur.max(0),
        })
    }

    pub fn cover() -> Option<Vec<u8>> {
        let s = best().ok()??;
        let props = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let th = props.Thumbnail().ok()?;
        let stream = th.OpenReadAsync().ok()?.join().ok()?;
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 8_000_000 { return None; }
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
        reader.LoadAsync(size).ok()?.join().ok()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf).ok()?;
        Some(buf)
    }

    /// Titres des fenetres visibles (les onglets actifs des navigateurs y figurent) : sert a reconnaitre le site qui joue le son.
    pub fn window_titles() -> Vec<String> {
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible};
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> windows::core::BOOL {
            let v = &mut *(l.0 as *mut Vec<String>);
            if IsWindowVisible(h).as_bool() {
                let mut buf = [0u16; 512];
                let n = GetWindowTextW(h, &mut buf);
                if n > 0 { v.push(String::from_utf16_lossy(&buf[..n as usize])); }
            }
            true.into()
        }
        let mut v: Vec<String> = Vec::new();
        unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut Vec<String> as isize)); }
        v
    }
    pub fn control(cmd: &str) -> bool {
        let Ok(Some(s)) = best() else { return false };
        let r = match cmd {
            "toggle" => s.TryTogglePlayPauseAsync(),
            "next" => s.TrySkipNextAsync(),
            "prev" => s.TrySkipPreviousAsync(),
            _ => return false,
        };
        r.and_then(|a| a.join()).unwrap_or(false)
    }
}

#[cfg(windows)]
pub use imp::{control, cover, now, window_titles};

#[cfg(not(windows))]
pub fn now() -> Option<Now> { None }
#[cfg(not(windows))]
pub fn cover() -> Option<Vec<u8>> { None }
#[cfg(not(windows))]
pub fn window_titles() -> Vec<String> { Vec::new() }
#[cfg(not(windows))]
pub fn control(_cmd: &str) -> bool { false }

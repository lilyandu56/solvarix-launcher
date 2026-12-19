//! Partage de l'écran de Minecraft (la fenêtre du jeu seulement) vers l'application mobile, et commandes tactiles.
//! Transport : WebSocket `/ws` du serveur MCP (même jeton). Images JPEG en binaire ; commandes en JSON texte.
//! Windows uniquement (capture de la fenêtre + injection clavier/souris) ; ailleurs, un message l'indique.
//! Deux réglages distincts dans Paramètres : « afficher » (mcp_stream) et « contrôler » (mcp_control), désactivés par défaut.

use axum::extract::ws::{Message, WebSocket};
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::AppState;

pub async fn session(app: AppHandle, mut sock: WebSocket) {
    let (view, control) = {
        let st = app.state::<AppState>();
        let c = st.cfg();
        (c.opt_bool("mcp_stream", false), c.opt_bool("mcp_control", false))
    };
    if !view {
        let _ = sock.send(Message::Text(json!({"t": "error", "m": "Le partage de l'écran est désactivé sur le PC (Paramètres › Contrôle à distance)."}).to_string())).await;
        return;
    }
    let playing = app.state::<AppState>().playing_name.lock().unwrap().clone(); imp::run(sock, control, keys_cfg(playing)).await;
}

/// Une fenêtre Minecraft est-elle ouverte ? (pour l'afficher dans les Paramètres)
pub fn game_window_open() -> bool { imp::find_game().is_some() }

#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn find_game() -> Option<isize> { None }
    pub async fn run(mut sock: WebSocket, _control: bool, _cfg: serde_json::Value) {
        let _ = sock.send(Message::Text(json!({"t": "error", "m": "Le partage de l'écran n'est disponible que sur Windows."}).to_string())).await;
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::collections::{HashSet, VecDeque};
    use std::ffi::c_void;
    use std::time::{Duration, Instant};

    use serde_json::Value;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    fn hw(h: isize) -> HWND { HWND(h as *mut c_void) }

    /// Fenêtre du jeu : classe GLFW (Minecraft Java) et titre contenant « Minecraft ».
    pub fn find_game() -> Option<isize> {
        unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
            let out = &mut *(l.0 as *mut Option<isize>);
            if IsWindowVisible(h).as_bool() {
                let mut cls = [0u16; 64];
                let n = GetClassNameW(h, &mut cls);
                let cls = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
                let mut t = [0u16; 256];
                let m = GetWindowTextW(h, &mut t);
                let title = String::from_utf16_lossy(&t[..m.max(0) as usize]);
                let test = std::env::var("SOLVARIX_STREAM_TITLE").ok().filter(|s| !s.is_empty()); // pour les essais uniquement
                let hit = match &test { Some(w) => title.contains(w.as_str()), None => cls == "GLFW30" && title.contains("Minecraft") };
                if hit { *out = Some(h.0 as isize); return false.into(); }
            }
            true.into()
        }
        let mut found: Option<isize> = None;
        unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut Option<isize> as isize)); }
        found
    }

    fn alive(h: isize) -> bool { unsafe { IsWindow(Some(hw(h))).as_bool() } }

    /// Capture le contenu de la fenêtre (même partiellement recouverte), réduit à `max_w` de large, puis l'encode en JPEG.
    fn grab_jpeg(h: isize, max_w: i32, quality: u8) -> Option<(Vec<u8>, i32, i32)> {
        unsafe {
            let w = hw(h);
            if IsIconic(w).as_bool() { return None; }
            let mut rc = RECT::default();
            GetClientRect(w, &mut rc).ok()?;
            let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
            if cw < 32 || ch < 32 { return None; }
            let screen = GetDC(None);
            let src = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, cw, ch);
            let old = SelectObject(src, bmp.into());
            // PW_CLIENTONLY (1) | PW_RENDERFULLCONTENT (2)
            let mut ok = false;
            // fenêtre au premier plan : copie directe de l'écran (rapide) ; sinon PrintWindow (plus lent, fonctionne même masqué)
            if windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() == w {
                let mut p0 = POINT { x: 0, y: 0 };
                let _ = ClientToScreen(w, &mut p0);
                let _ = BitBlt(src, 0, 0, cw, ch, Some(screen), p0.x, p0.y, SRCCOPY);
                ok = !looks_black(src, cw, ch);
            }
            if !ok { ok = PrintWindow(w, src, PRINT_WINDOW_FLAGS(3)).as_bool(); }
            if ok { ok = !looks_black(src, cw, ch); }
            if !ok {
                // repli : copie de l'écran à l'endroit de la fenêtre (elle doit être visible)
                let mut p = POINT { x: 0, y: 0 };
                let _ = ClientToScreen(w, &mut p);
                let _ = BitBlt(src, 0, 0, cw, ch, Some(screen), p.x, p.y, SRCCOPY);
            }
            let (tw, th) = if cw > max_w { (max_w, (ch as i64 * max_w as i64 / cw as i64) as i32) } else { (cw, ch) };
            let dst = CreateCompatibleDC(Some(screen));
            let bmp2 = CreateCompatibleBitmap(screen, tw, th);
            let old2 = SelectObject(dst, bmp2.into());
            SetStretchBltMode(dst, HALFTONE);
            let _ = StretchBlt(dst, 0, 0, tw, th, Some(src), 0, 0, cw, ch, SRCCOPY);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = tw;
            bmi.bmiHeader.biHeight = -th; // de haut en bas
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;
            let mut px = vec![0u8; (tw * th * 4) as usize];
            let lines = GetDIBits(dst, bmp2, 0, th as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bmi, DIB_RGB_COLORS);
            SelectObject(dst, old2);
            let _ = DeleteObject(bmp2.into());
            let _ = DeleteDC(dst);
            SelectObject(src, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(src);
            ReleaseDC(None, screen);
            if lines == 0 { return None; }
            let mut out = Vec::with_capacity(64 * 1024);
            jpeg_encoder::Encoder::new(&mut out, quality).encode(&px, tw as u16, th as u16, jpeg_encoder::ColorType::Bgra).ok()?;
            Some((out, cw, ch))
        }
    }

    /// Vrai si quelques points de l'image sont tous noirs (PrintWindow ne sait pas toujours capturer les fenêtres OpenGL).
    unsafe fn looks_black(dc: HDC, w: i32, h: i32) -> bool {
        for i in 1..=6 {
            let c = GetPixel(dc, w * i / 7, h * i / 7);
            if c.0 != 0 && c.0 != 0xFFFF_FFFF { return false; }
        }
        true
    }

    // ───── commandes ─────
    fn vk_of(name: &str) -> Option<u16> {
        Some(match name {
            "w" => 0x57, "a" => 0x41, "s" => 0x53, "d" => 0x44, "e" => 0x45, "q" => 0x51, "t" => 0x54, "f" => 0x46,
            "space" => 0x20, "shift" => 0xA0, "ctrl" => 0xA2, "tab" => 0x09, "esc" => 0x1B, "enter" => 0x0D, "backspace" => 0x08, "slash" => 0xBF,
            "up" => 0x26, "down" => 0x28, "left" => 0x25, "right" => 0x27,
            "f1" => 0x70, "f2" => 0x71, "f3" => 0x72, "f5" => 0x74, "f11" => 0x7A,
            n if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() && n != "0" => 0x30 + (n.as_bytes()[0] - b'0') as u16,
            n if n.len() == 1 && n.as_bytes()[0].is_ascii_alphabetic() => 0x41 + (n.as_bytes()[0].to_ascii_lowercase() - b'a') as u16,
            n if n.starts_with('f') && n[1..].parse::<u16>().map_or(false, |k| (1..=12).contains(&k)) => 0x6F + n[1..].parse::<u16>().unwrap_or(0),
            _ => return None,
        })
    }

    fn send(inputs: &[INPUT]) { unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32); } }

    fn key(vk: u16, down: bool) {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        let flags = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
        send(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }]);
    }
    fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) {
        send(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }]);
    }
    fn button(b: u8, down: bool) {
        let f = match (b, down) { (b'l', true) => MOUSEEVENTF_LEFTDOWN, (b'l', false) => MOUSEEVENTF_LEFTUP, (b'r', true) => MOUSEEVENTF_RIGHTDOWN,
            (b'r', false) => MOUSEEVENTF_RIGHTUP, (b'm', true) => MOUSEEVENTF_MIDDLEDOWN, _ => MOUSEEVENTF_MIDDLEUP };
        mouse(0, 0, 0, f);
    }
    fn type_text(s: &str) {
        for u in s.encode_utf16().take(200) {
            for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                send(&[INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: u, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }]);
            }
        }
    }

    /// Met la fenêtre du jeu au premier plan (nécessaire pour que Minecraft reçoive les commandes).
    fn focus(h: isize) {
        unsafe {
            let w = hw(h);
            if GetForegroundWindow() == w { return; }
            if IsIconic(w).as_bool() { let _ = ShowWindow(w, SW_RESTORE); }
            key(0x12, true); key(0x12, false); // touche Alt : autorise le changement de fenêtre active
            let _ = SetForegroundWindow(w);
        }
    }

    #[derive(Default)]
    struct Held { keys: HashSet<u16>, btns: HashSet<u8> }
    impl Held {
        fn release_all(&mut self) {
            for k in self.keys.drain() { key(k, false); }
            for b in self.btns.drain() { button(b, false); }
        }
    }

    /// Position réelle du curseur dans la zone de jeu, en 0..1 (envoyée au téléphone pour l'afficher).
    fn cursor_norm(game: isize) -> Option<(f64, f64)> {
        unsafe {
            let w = hw(game);
            let mut p = POINT::default();
            GetCursorPos(&mut p).ok()?;
            let _ = ScreenToClient(w, &mut p);
            let mut rc = RECT::default();
            GetClientRect(w, &mut rc).ok()?;
            let (cw, ch) = ((rc.right - rc.left) as f64, (rc.bottom - rc.top) as f64);
            if cw <= 0.0 || ch <= 0.0 { return None; }
            Some((p.x as f64 / cw, p.y as f64 / ch))
        }
    }

    fn handle_input(v: &Value, game: isize, held: &mut Held) {
        let t = v["t"].as_str().unwrap_or("");
        let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
        let down = v["d"].as_i64().unwrap_or(0) != 0;
        match t {
            "k" => if let Some(vk) = v["k"].as_str().and_then(vk_of) {
                focus(game);
                if down { held.keys.insert(vk); } else { held.keys.remove(&vk); }
                key(vk, down);
            },
            "b" => {
                let b = v["b"].as_str().and_then(|s| s.bytes().next()).filter(|c| matches!(c, b'l' | b'r' | b'm'));
                if let Some(b) = b { focus(game); if down { held.btns.insert(b); } else { held.btns.remove(&b); } button(b, down); }
            }
            "m" => { focus(game); mouse((n("dx").clamp(-300.0, 300.0)) as i32, (n("dy").clamp(-300.0, 300.0)) as i32, 0, MOUSEEVENTF_MOVE); }
            "s" => { focus(game); mouse(0, 0, if n("d") > 0.0 { 120 } else { -120 }, MOUSEEVENTF_WHEEL); }
            "c" => unsafe { // curseur absolu (menus) : x et y entre 0 et 1 dans la zone de jeu
                focus(game);
                let mut rc = RECT::default();
                if GetClientRect(hw(game), &mut rc).is_ok() {
                    let mut p = POINT { x: (n("x").clamp(0.0, 1.0) * (rc.right - rc.left) as f64) as i32, y: (n("y").clamp(0.0, 1.0) * (rc.bottom - rc.top) as f64) as i32 };
                    let _ = ClientToScreen(hw(game), &mut p);
                    let _ = SetCursorPos(p.x, p.y);
                }
            },
            "txt" => { focus(game); type_text(v["s"].as_str().unwrap_or("")); if v["enter"].as_bool().unwrap_or(false) { key(0x0D, true); key(0x0D, false); } }
            "rel" => held.release_all(),
            "focus" => focus(game),
            _ => {}
        }
    }

    struct MobileFlag;
impl Drop for MobileFlag { fn drop(&mut self) { crate::sync::send_current("mobile 0"); } }

pub async fn run(mut sock: WebSocket, control: bool, cfg: serde_json::Value) {
        let mut held = Held::default();
        let (mut max_w, mut quality) = (960i32, 60u8);
        let (mut inflight, mut good) = (0u32, 0u32);
        let mut sent: VecDeque<Instant> = VecDeque::new();
        let mut rtt = 80.0f32;
        let mut dims = (0i32, 0i32);
        let mut last_pos = (i32::MIN, i32::MIN);
        let mut game: Option<isize> = None;
        let mut last_wait = Instant::now() - Duration::from_secs(10);
        let mut tick = tokio::time::interval(Duration::from_millis(33));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let _ = sock.send(Message::Text(json!({"t": "hello", "control": control}).to_string())).await;
        let _ = sock.send(Message::Text(cfg.to_string())).await;
        crate::sync::send_current("mobile 1"); let _mobile = MobileFlag;
        // Capture dans une tâche séparée : la boucle de réception des accusés n'attend plus la capture.
        // La tâche fournit toujours la dernière image disponible (les intermédiaires sont abandonnées).
        let (gtx, grx) = tokio::sync::watch::channel::<Option<isize>>(None);
        let (ptx, prx) = tokio::sync::watch::channel::<(i32, u8)>((960i32, 60u8));
        let (ftx, mut frx) = tokio::sync::watch::channel::<Option<(Vec<u8>, i32, i32)>>(None);
        let capture = tokio::spawn(async move {
            loop {
                let g = *grx.borrow();
                match g {
                    Some(h) => {
                        let (mw, q) = *prx.borrow();
                        let f = tokio::task::spawn_blocking(move || grab_jpeg(h, mw, q)).await.ok().flatten();
                        if f.is_some() && ftx.send(f).is_err() { break; }
                    }
                    None => tokio::time::sleep(Duration::from_millis(100)).await,
                }
            }
        });
        loop {
            tokio::select! {
                m = sock.recv() => match m {
                    Some(Ok(Message::Text(t))) => {
                        let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                        match v["t"].as_str().unwrap_or("") {
                            "a" => {
                                inflight = inflight.saturating_sub(1);
                                if let Some(at) = sent.pop_front() {
                                    rtt = rtt * 0.8 + at.elapsed().as_secs_f32() * 1000.0 * 0.2;
                                    // qualité adaptative : on réduit si le réseau ralentit, on remonte s'il est rapide
                                    let before = (max_w, quality);
                                    if rtt > 220.0 && max_w > 480 { max_w -= 160; quality = quality.saturating_sub(5).max(40); good = 0; }
                                    else if rtt < 90.0 { good += 1; if good >= 40 && max_w < 1280 { max_w += 160; quality = (quality + 5).min(70); good = 0; } }
                                    else { good = 0; }
                                    if (max_w, quality) != before { let _ = ptx.send((max_w, quality)); }
                                }
                            }
                            _ if control => { if let Some(g) = game { handle_input(&v, g, &mut held); } else if v["t"] == "rel" { held.release_all(); } }
                            _ => {}
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    _ => {}
                },
                _ = tick.tick() => {
                    if !game.map(alive).unwrap_or(false) { game = find_game(); let _ = gtx.send(game); }
                    let Some(_) = game else {
                        if last_wait.elapsed() > Duration::from_secs(1) {
                            last_wait = Instant::now();
                            if sock.send(Message::Text(json!({"t": "wait", "m": "Minecraft n'est pas lancé sur le PC."}).to_string())).await.is_err() { break; }
                        }
                        continue;
                    };
                                        if let Some(g) = game {
                        if let Some((x, y)) = cursor_norm(g) {
                            let k = ((x * 1000.0).round() as i32, (y * 1000.0).round() as i32);
                            if k != last_pos {
                                last_pos = k;
                                if sock.send(Message::Text(json!({"t": "pos", "x": x, "y": y}).to_string())).await.is_err() { break; }
                            }
                        }
                    }
                    if inflight >= 2 { continue; } // le téléphone n'a pas encore affiché les images précédentes
                    if frx.has_changed().unwrap_or(false) {
                        let frame = frx.borrow_and_update().clone();
                        if let Some((jpg, w, h)) = frame {
                            if (w, h) != dims {
                                dims = (w, h);
                                if sock.send(Message::Text(json!({"t": "size", "w": w, "h": h}).to_string())).await.is_err() { break; }
                            }
                            if sock.send(Message::Binary(jpg)).await.is_err() { break; }
                            inflight += 1;
                            sent.push_back(Instant::now());
                            if sent.len() > 8 { sent.pop_front(); }
                        }
                    }
                }
            }
        }
        capture.abort();
        held.release_all(); // jamais de touche bloquée si le téléphone se déconnecte
    }
}

/// Réglages de touches du PC, lus dans options.txt de l'instance la plus récemment modifiée.
/// Le téléphone s'aligne dessus : mêmes touches, et bascule/maintien identiques à Minecraft.
pub fn keys_cfg(playing: Option<String>) -> serde_json::Value { let c = crate::config::Config::load(); let of_playing = playing.and_then(|n| c.find(&n).map(|i| c.gamedir(i).join("options.txt"))).filter(|p| p.exists());
    let mut best: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    if let Ok(rd) = std::fs::read_dir(crate::config::instances_dir()) {
        for e in rd.flatten() {
            let p = e.path().join("options.txt");
            if let Ok(m) = p.metadata().and_then(|m| m.modified()) {
                if best.as_ref().map_or(true, |(t, _)| m > *t) { best = Some((m, p)); }
            }
        }
    }
    let text = of_playing.or_else(|| best.map(|(_, p)| p)).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let opts = parse_options(&text);
    let kb = |id: &str, dflt: &str| -> String {
        opts.get(&format!("key_key.{id}")).and_then(|v| mc_key_to_short(v)).unwrap_or_else(|| dflt.to_string())
    };
    let flag = |k: &str| opts.get(k).map(|v| v == "true").unwrap_or(false);
    serde_json::json!({
        "t": "cfg",
        "toggleSprint": flag("toggleSprint"),
        "toggleCrouch": flag("toggleCrouch"),
        "keys": {
            "sneak": kb("sneak", "shift"), "sprint": kb("sprint", "ctrl"), "jump": kb("jump", "space"), "forward": kb("forward", "w"), "back": kb("back", "s"), "left": kb("left", "a"), "right": kb("right", "d"),
            "inventory": kb("inventory", "e"), "drop": kb("drop", "q"), "togglePerspective": kb("togglePerspective", "f5"),
        }
    })
}

/// options.txt : lignes `cle:valeur`.
pub fn parse_options(text: &str) -> std::collections::HashMap<String, String> {
    text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect()
}

/// Nom Minecraft (`key.keyboard.left.shift`) -> nom court utilisé par le PC (`shift`). None si non clavier.
pub fn mc_key_to_short(v: &str) -> Option<String> {
    let n = v.strip_prefix("key.keyboard.")?;
    let s = match n {
        "left.shift" | "right.shift" => "shift".to_string(),
        "left.control" | "right.control" => "ctrl".to_string(),
        "escape" => "esc".to_string(),
        "unknown" => return None,
        x if x.len() == 1 => x.to_string(),
        x if x.starts_with('f') && x.len() <= 3 && x[1..].chars().all(|c| c.is_ascii_digit()) => x.to_string(),
        x => x.to_string(),
    };
    Some(s)
}

#[cfg(test)]
mod keys_tests {
    use super::*;

    #[test]
    fn traduit_les_touches_minecraft() {
        assert_eq!(mc_key_to_short("key.keyboard.left.shift").as_deref(), Some("shift"));
        assert_eq!(mc_key_to_short("key.keyboard.left.control").as_deref(), Some("ctrl"));
        assert_eq!(mc_key_to_short("key.keyboard.f5").as_deref(), Some("f5"));
        assert_eq!(mc_key_to_short("key.keyboard.e").as_deref(), Some("e"));
        assert_eq!(mc_key_to_short("key.mouse.left"), None);
        assert_eq!(mc_key_to_short("key.keyboard.unknown"), None);
    }

    #[test]
    fn lit_options_txt() {
        let o = parse_options("toggleSprint:false\ntoggleCrouch:true\nkey_key.sneak:key.keyboard.left.shift\n");
        assert_eq!(o.get("toggleCrouch").map(String::as_str), Some("true"));
        assert_eq!(o.get("key_key.sneak").map(String::as_str), Some("key.keyboard.left.shift"));
    }
}
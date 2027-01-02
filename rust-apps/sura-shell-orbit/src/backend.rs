use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, MapState, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::CURRENT_TIME;

#[derive(Clone, Debug)]
pub struct App {
    pub id: String,
    pub name: String,
    pub name_ru: String,
    pub name_en: String,
    pub icon_path: String,
    pub exec: String,
    pub categories: String,
    pub wm_class: String,
}

fn share_root() -> String {
    std::env::var("SURA_USR_SHARE")
        .unwrap_or_else(|_| "/usr/share".to_string())
        .trim_end_matches('/')
        .to_string()
}

fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/root".to_string())
}

fn file_url(path: &str) -> String {
    if path.is_empty() {
        String::new()
    } else if path.starts_with("file://") {
        path.to_string()
    } else {
        format!("file://{}", path)
    }
}

pub fn resolve_icon(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        return String::new();
    }
    // Prefer the VolgaOS graphite SVG icons shipped in hicolor scalable/apps.
    if !name.contains('/') {
        let share = share_root();
        let direct = format!("{}/icons/hicolor/scalable/apps/{}.svg", share, name);
        if Path::new(&direct).exists() {
            return direct;
        }
        let direct_png = format!("{}/icons/hicolor/scalable/apps/{}.png", share, name);
        if Path::new(&direct_png).exists() {
            return direct_png;
        }
    }
    if name.contains('/') {
        if Path::new(name).exists() {
            return name.to_string();
        }
        let share = share_root();
        if let Some(rest) = name.strip_prefix("/usr/share/") {
            let alt = format!("{}/{}", share, rest);
            if Path::new(&alt).exists() {
                return alt;
            }
        }
        return String::new();
    }
    let share = share_root();
    let sizes = [
        "scalable", "512x512", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32",
        "24x24", "22x22", "16x16",
    ];
    let exts = ["svg", "png", "xpm"];
    let mut roots = vec![format!("{}/pixmaps", share)];
    if let Ok(entries) = fs::read_dir(format!("{}/icons", share)) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                roots.push(p.to_string_lossy().to_string());
            }
        }
    }
    for base in &roots {
        for size in &sizes {
            for ext in &exts {
                let p = format!("{}/{}/apps/{}.{}", base, size, name, ext);
                if Path::new(&p).exists() {
                    return p;
                }
            }
        }
        for ext in &exts {
            let p = format!("{}/apps/{}.{}", base, name, ext);
            if Path::new(&p).exists() {
                return p;
            }
        }
    }
    for ext in &exts {
        let p = format!("{}/{}.{}", roots[0], name, ext);
        if Path::new(&p).exists() {
            return p;
        }
    }
    String::new()
}

fn canonical_names(id: &str, en: String, ru: String) -> (String, String) {
    match id {
        "firefox-esr.desktop" | "firefox.desktop" => ("Firefox".into(), "Firefox".into()),
        "vterminal.desktop" => ("VTerminal".into(), "VTerminal".into()),
        "volga-settings.desktop" => ("Settings".into(), "Settings".into()),
        "volga-files.desktop" => ("Files".into(), "Files".into()),
        "volzhskiy-ota.desktop" => ("Volzhskiy OTA".into(), "Volzhskiy OTA".into()),
        "volga-monitor.desktop" => ("Monitor".into(), "Monitor".into()),
        "volga-notes.desktop" => ("Notes".into(), "Notes".into()),
        "calamares-install-debian.desktop" => ("Install VolgaOS".into(), "Install VolgaOS".into()),
        _ => (en, ru),
    }
}

fn app_rank(id: &str) -> u8 {
    match id {
        "firefox-esr.desktop" | "firefox.desktop" => 0,
        "vterminal.desktop" => 1,
        "volga-settings.desktop" => 2,
        "volga-files.desktop" => 3,
        "volzhskiy-ota.desktop" => 4,
        "volga-monitor.desktop" => 5,
        "volga-notes.desktop" => 6,
        "calamares-install-debian.desktop" => 7,
        _ => 20,
    }
}

fn parse_desktop(path: &Path, content: &str) -> Option<App> {
    let id = path.file_name()?.to_string_lossy().to_string();
    let mut in_entry = false;
    let mut name_default = String::new();
    let mut name_ru_raw = String::new();
    let mut name_en_raw = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut categories = String::new();
    let mut entry_type = String::new();
    let mut only_show = String::new();
    let mut not_show = String::new();
    let mut nodisplay = false;
    let mut hidden = false;
    let mut wm_class = String::new();

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else { continue };
        let val = val.trim();
        match key {
            "Name" => name_default = val.to_string(),
            "Name[ru]" => name_ru_raw = val.to_string(),
            "Name[en]" | "Name[en_US]" | "Name[en_GB]" => {
                if name_en_raw.is_empty() {
                    name_en_raw = val.to_string();
                }
            }
            "Icon" => icon = val.to_string(),
            "Exec" => exec = val.to_string(),
            "Categories" => categories = val.to_string(),
            "Type" => entry_type = val.to_string(),
            "OnlyShowIn" => only_show = val.to_string(),
            "NotShowIn" => not_show = val.to_string(),
            "NoDisplay" => nodisplay = val.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
            "StartupWMClass" => wm_class = val.to_string(),
            _ => {}
        }
    }

    if entry_type != "Application" && !entry_type.is_empty() {
        return None;
    }
    if nodisplay || hidden || exec.is_empty() {
        return None;
    }
    if !only_show.is_empty()
        && !only_show
            .split(';')
            .any(|s| s.eq_ignore_ascii_case("Sura") || s.eq_ignore_ascii_case("Sura-Orbit"))
    {
        return None;
    }
    if not_show
        .split(';')
        .any(|s| s.eq_ignore_ascii_case("Sura") || s.eq_ignore_ascii_case("Sura-Orbit"))
    {
        return None;
    }

    let base_name = if !name_default.is_empty() {
        name_default
    } else if !name_en_raw.is_empty() {
        name_en_raw.clone()
    } else {
        name_ru_raw.clone()
    };
    let mut name_en = if !name_en_raw.is_empty() {
        name_en_raw
    } else {
        base_name.clone()
    };
    let mut name_ru = if !name_ru_raw.is_empty() {
        name_ru_raw
    } else {
        name_en.clone()
    };
    if name_en.is_empty() {
        name_en = name_ru.clone();
    }
    if name_ru.is_empty() {
        name_ru = name_en.clone();
    }

    // System utilities and non-GUI helpers stay out of the fan launcher.
    let hay = format!("{} {} {} {}", id, name_en, name_ru, exec).to_lowercase();
    if hay.contains("picom")
        || hay.contains("xterm")
        || hay.contains("uxterm")
        || hay.contains("blueman")
        || id == "vim.desktop"
    {
        return None;
    }

    let (name_en, name_ru) = canonical_names(&id, name_en, name_ru);
    let icon_path = resolve_icon(if icon.is_empty() {
        "application-x-executable"
    } else {
        &icon
    });

    Some(App {
        id,
        name: name_en.clone(),
        name_ru,
        name_en,
        icon_path,
        exec,
        categories,
        wm_class,
    })
}

pub fn load_apps() -> Vec<App> {
    let share = share_root();
    let mut dirs = vec![
        format!("{}/.local/share/applications", home_dir()),
        format!("{}/applications", share),
    ];
    dirs.dedup();
    let mut apps: Vec<App> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("desktop"))
            .collect();
        paths.sort();
        for path in paths {
            let id = match path.file_name() {
                Some(n) => n.to_string_lossy().to_string(),
                None => continue,
            };
            if seen.contains(&id) {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&path) {
                if let Some(app) = parse_desktop(&path, &content) {
                    seen.insert(id);
                    apps.push(app);
                }
            }
        }
    }
    apps.sort_by(|a, b| {
        app_rank(&a.id)
            .cmp(&app_rank(&b.id))
            .then_with(|| a.name_en.to_lowercase().cmp(&b.name_en.to_lowercase()))
    });
    apps
}

fn icon_src(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if path.ends_with(".svg") {
        if let Ok(bytes) = fs::read(path) {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            return format!("data:image/svg+xml;base64,{}", b64);
        }
    }
    file_url(path)
}

pub fn apps_json() -> String {
    let apps = load_apps();
    let arr: Vec<Value> = apps
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "name": a.name,
                "nameRu": a.name_ru,
                "nameEn": a.name_en,
                "icon": icon_src(&a.icon_path),
                "exec": a.exec,
                "categories": a.categories,
            })
        })
        .collect();
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

pub fn desktop_json() -> String {
    let items = vec![
        ("install", "Install VolgaOS", "volga-installer", "calamares-install-debian"),
        ("terminal", "VTerminal", "vterminal", "/usr/bin/vterminal"),
        ("settings", "Settings", "volga-settings", "/usr/bin/volga-settings"),
        ("files", "Files", "volga-files", "/usr/bin/volga-files"),
    ];
    let mut arr = Vec::new();
    for (id, label, icon, path) in items {
        let icon_path = resolve_icon(icon);
        arr.push(json!({
            "id": id,
            "label": label,
            "icon": icon_src(&icon_path),
            "path": path,
        }));
    }
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

pub fn clean_exec(exec: &str) -> String {
    exec.split_whitespace()
        .filter(|t| !(t.starts_with('%') && t.len() == 2))
        .collect::<Vec<_>>()
        .join(" ")
}

fn battery_values() -> (u32, bool, bool) {
    let mut percent = 0;
    let mut charging = false;
    let mut found = false;
    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("BAT") {
                found = true;
                let base = e.path();
                if let Ok(cap) = fs::read_to_string(base.join("capacity")) {
                    percent = cap.trim().parse().unwrap_or(0);
                }
                if let Ok(st) = fs::read_to_string(base.join("status")) {
                    charging = st.trim() == "Charging";
                }
                break;
            }
        }
    }
    (percent, charging, found)
}

pub fn battery_json() -> String {
    let (percent, charging, found) = battery_values();
    json!({"percent": percent, "charging": charging, "found": found}).to_string()
}

fn read_volume() -> Option<u32> {
    let attempts: [(&str, &[&str]); 2] = [
        ("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]),
        ("amixer", &["get", "Master"]),
    ];
    for (cmd, args) in attempts {
        let Ok(out) = Command::new(cmd).args(args).output() else { continue };
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        if let Some(idx) = text.find('%') {
            let prefix = &text[..idx];
            let digits: String = prefix
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if let Ok(v) = digits.parse::<u32>() {
                return Some(v.min(100));
            }
        }
    }
    None
}

fn network_up() -> bool {
    if let Ok(entries) = fs::read_dir("/sys/class/net") {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == "lo" {
                continue;
            }
            let state = fs::read_to_string(e.path().join("operstate")).unwrap_or_default();
            if state.trim() == "up" {
                return true;
            }
        }
    }
    false
}

pub fn system_info_json() -> String {
    let (battery_percent, charging, battery_found) = battery_values();
    let volume = read_volume().unwrap_or(70);
    json!({
        "wifi": network_up(),
        "volume": volume,
        "batteryPercent": battery_percent,
        "charging": charging,
        "batteryFound": battery_found,
    })
    .to_string()
}

fn pinned_path() -> PathBuf {
    PathBuf::from(home_dir()).join(".config/sura-orbit/pinned.json")
}

fn default_pinned() -> Vec<String> {
    vec![
        "firefox-esr.desktop".to_string(),
        "vterminal.desktop".to_string(),
        "volga-settings.desktop".to_string(),
        "volga-files.desktop".to_string(),
    ]
}

pub fn pinned_json() -> String {
    if let Ok(text) = fs::read_to_string(pinned_path()) {
        if let Ok(list) = serde_json::from_str::<Vec<String>>(&text) {
            return serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string());
        }
    }
    serde_json::to_string(&default_pinned()).unwrap_or_else(|_| "[]".to_string())
}

pub fn save_pinned(list: &[String]) -> Result<(), String> {
    let path = pinned_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut unique: Vec<String> = Vec::new();
    for id in list {
        let id = id.trim();
        if !id.is_empty() && !unique.iter().any(|x| x == id) {
            unique.push(id.to_string());
        }
    }
    let text = serde_json::to_string_pretty(&unique).map_err(|e| e.to_string())?;
    fs::write(&path, format!("{}\n", text)).map_err(|e| e.to_string())
}

fn intern(conn: &RustConnection, name: &str) -> Atom {
    conn.intern_atom(false, name.as_bytes())
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| r.atom)
        .unwrap_or(0)
}

fn get_u32(conn: &RustConnection, win: Window, prop: Atom, typ: AtomEnum) -> Vec<u32> {
    conn.get_property(false, win, prop, typ, 0, 1024)
        .ok()
        .and_then(|c| c.reply().ok())
        .and_then(|r| r.value32().map(|v| v.collect()))
        .unwrap_or_default()
}

fn get_text<A: Into<Atom>, B: Into<Atom>>(
    conn: &RustConnection,
    win: Window,
    prop: A,
    typ: B,
) -> String {
    conn.get_property(false, win, prop, typ, 0, 1024)
        .ok()
        .and_then(|c| c.reply().ok())
        .map(|r| String::from_utf8_lossy(&r.value).to_string())
        .unwrap_or_default()
}

fn wm_class_of(conn: &RustConnection, win: Window) -> String {
    let raw = get_text(conn, win, AtomEnum::WM_CLASS, AtomEnum::STRING);
    raw.split('\0')
        .filter(|s| !s.trim().is_empty())
        .last()
        .unwrap_or("")
        .trim()
        .to_lowercase()
}

fn title_of(conn: &RustConnection, win: Window, net_wm_name: Atom, utf8: Atom) -> String {
    let t = get_text(conn, win, net_wm_name, utf8);
    if !t.trim().is_empty() {
        return t;
    }
    get_text(conn, win, AtomEnum::WM_NAME, AtomEnum::STRING)
        .trim()
        .to_string()
}

fn exec_basename(exec: &str) -> String {
    exec.split_whitespace()
        .next()
        .unwrap_or("")
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase()
}

fn match_app<'a>(apps: &'a [App], class: &str, title: &str) -> Option<&'a App> {
    let cls = class.trim().to_lowercase();
    let title_l = title.trim().to_lowercase();
    if !cls.is_empty() {
        if let Some(a) = apps.iter().find(|a| {
            let id_base = a.id.trim_end_matches(".desktop").to_lowercase();
            id_base == cls
                || a.wm_class.to_lowercase() == cls
                || exec_basename(&a.exec) == cls
        }) {
            return Some(a);
        }
    }
    if !title_l.is_empty() {
        if let Some(a) = apps.iter().find(|a| {
            let n = a.name_en.to_lowercase();
            !n.is_empty() && title_l.starts_with(&n)
        }) {
            return Some(a);
        }
    }
    None
}

pub fn newyear_enabled() -> bool {
    let path = format!("{}/.config/sura-orbit/theme.json", home_dir());
    let raw = fs::read_to_string(&path).unwrap_or_default();
    let val = raw.trim().to_lowercase();
    if val.contains("\"new_year_theme\"") {
        if val.contains("auto") {
            // auto: enabled until 2027-02-01
        } else if val.contains("true") {
            return true;
        } else if val.contains("false") {
            return false;
        }
    }
    // auto / empty / default: date < 2027-02-01
    let today = std::process::Command::new("date")
        .arg("+%Y-%m-%d")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default()
        .trim()
        .to_string();
    today < "2027-02-01".to_string()
}

pub fn windows_json() -> String {
    let empty = json!({"windows": [], "active": 0, "desktop": 0, "desktops": 4}).to_string();
    let Ok((conn, screen_num)) = RustConnection::connect(None) else {
        return empty;
    };
    let root = conn.setup().roots[screen_num].root;
    let net_client_list = intern(&conn, "_NET_CLIENT_LIST");
    let net_active_window = intern(&conn, "_NET_ACTIVE_WINDOW");
    let net_current_desktop = intern(&conn, "_NET_CURRENT_DESKTOP");
    let net_number_of_desktops = intern(&conn, "_NET_NUMBER_OF_DESKTOPS");
    let net_wm_name = intern(&conn, "_NET_WM_NAME");
    let net_wm_desktop = intern(&conn, "_NET_WM_DESKTOP");
    let utf8 = intern(&conn, "UTF8_STRING");

    let mut client_ids = get_u32(&conn, root, net_client_list, AtomEnum::WINDOW);
    // Some GTK4 windows map without MapRequest and never reach _NET_CLIENT_LIST.
    // Add visible top-level windows (with a title or WM_CLASS) as a fallback.
    if let Ok(tree) = conn.query_tree(root).ok().and_then(|c| c.reply().ok()) {
        for w in tree.children {
            if client_ids.contains(&w) { continue; }
            let attrs = conn.get_window_attributes(w).ok().and_then(|c| c.reply().ok());
            if attrs.map(|a| a.map_state == MapState::VIEWABLE && !a.override_redirect) != Some(true) {
                continue;
            }
            let t = title_of(&conn, w, net_wm_name, utf8);
            let cls = wm_class_of(&conn, w);
            if t.is_empty() && cls.is_empty() { continue; }
            if t.to_lowercase().starts_with("sura-desktop") || cls.contains("sura-shell") { continue; }
            client_ids.push(w);
        }
    }
    let active = get_u32(&conn, root, net_active_window, AtomEnum::WINDOW)
        .first()
        .copied()
        .unwrap_or(0);
    let desktop = get_u32(&conn, root, net_current_desktop, AtomEnum::CARDINAL)
        .first()
        .copied()
        .unwrap_or(0);
    let desktops = get_u32(&conn, root, net_number_of_desktops, AtomEnum::CARDINAL)
        .first()
        .copied()
        .unwrap_or(4)
        .max(1);

    let apps = load_apps();
    let mut windows = Vec::new();
    for wid in client_ids {
        let title = title_of(&conn, wid, net_wm_name, utf8);
        let class = wm_class_of(&conn, wid);
        let title_l = title.to_lowercase();
        if title_l.starts_with("sura-desktop") || class.contains("sura-shell") {
            continue;
        }
        // Only report mapped windows on the current desktop.
        let viewable = conn
            .get_window_attributes(wid)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|a| a.map_state == MapState::VIEWABLE)
            .unwrap_or(false);
        if !viewable {
            continue;
        }
        let win_desktop = get_u32(&conn, wid, net_wm_desktop, AtomEnum::CARDINAL)
            .first()
            .copied()
            .unwrap_or(desktop);
        if win_desktop != 0xFFFF_FFFF && win_desktop != desktop {
            continue;
        }
        let app = match_app(&apps, &class, &title);
        let geom = conn
            .get_geometry(wid)
            .ok()
            .and_then(|r| r.reply().ok());
        let (gw, gh) = geom
            .map(|g| (g.width as i32, g.height as i32))
            .unwrap_or((0, 0));
        // Client coordinates are relative to its WM frame; translate to root.
        let (cx, cy) = conn
            .translate_coordinates(wid, root, 0, 0)
            .ok()
            .and_then(|r| r.reply().ok())
            .map(|c| (c.dst_x as i32, c.dst_y as i32))
            .unwrap_or_else(|| {
                geom.map(|g| (g.x as i32, g.y as i32)).unwrap_or((0, 0))
            });
        // CSD clients are not reparented, so their top edge is the client top.
        let parent = conn
            .query_tree(wid)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|t| t.parent)
            .unwrap_or(root);
        let (x, y, w, h) = if parent == root {
            (cx.max(0), cy.max(0), gw, gh)
        } else {
            // Frame top-left sits 1px left and 29px (TITLE_H + 1) above the client.
            ((cx - 1).max(0), (cy - 29).max(0), gw + 2, gh + 30)
        };
        windows.push(json!({
            "id": wid,
            "title": title,
            "class": class,
            "appId": app.map(|a| a.id.clone()).unwrap_or_default(),
            "icon": app.map(|a| file_url(&a.icon_path)).unwrap_or_default(),
            "x": x,
            "y": y,
            "w": w,
            "h": h,
        }));
    }

    json!({
        "windows": windows,
        "active": active,
        "desktop": desktop,
        "desktops": desktops,
    })
    .to_string()
}

fn send_root_message(window: Window, type_name: &str, data: [u32; 5]) -> bool {
    let Ok((conn, screen_num)) = RustConnection::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen_num].root;
    let atom = intern(&conn, type_name);
    if atom == 0 {
        return false;
    }
    let ev = ClientMessageEvent::new(32, window, atom, data);
    let _ = conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
        ev,
    );
    let _ = conn.flush();
    true
}

pub fn focus_window(wid: u32) {
    if wid != 0 {
        send_root_message(wid, "_NET_ACTIVE_WINDOW", [2, CURRENT_TIME, 0, 0, 0]);
    }
}

pub fn minimize_window(wid: u32) {
    if wid != 0 {
        send_root_message(wid, "WM_CHANGE_STATE", [3, 0, 0, 0, 0]);
    }
}

pub fn set_desktop(desktop: u32) {
    if let Ok((conn, screen_num)) = RustConnection::connect(None) {
        let root = conn.setup().roots[screen_num].root;
        let atom = intern(&conn, "_NET_CURRENT_DESKTOP");
        let ev = ClientMessageEvent::new(32, root, atom, [desktop, CURRENT_TIME, 0, 0, 0]);
        let _ = conn.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            ev,
        );
        let _ = conn.flush();
    }
}

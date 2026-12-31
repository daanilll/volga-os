// Sura Shell — top panel (3 floating islands), dock, desktop & launcher for VolgaOS / Sura UI
use gtk4::prelude::*;
use gtk4::{
    Align, Application, Box as GtkBox, Button, CenterBox, ContentFit, DrawingArea, EventControllerKey, Image,
    Label, ListBox, ListBoxRow, Orientation, Overlay, Picture, Popover, ScrolledWindow,
    SearchEntry, Window,
};
use libadwaita as adw;
use adw::prelude::*;
use gtk4::gdk::Key;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode, Window as XWindow};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::CURRENT_TIME;

const ACCENT: &str = "#5882FA";
const BG: &str = "#0D1322";

const CSS: &str = r#"
window.sura-panel, window.sura-dockwin { background: transparent; background-color: transparent; }
window.sura-desktopwin { background-color: #0D1322; }
.island {
  background-color: rgba(13, 19, 34, 0.90);
  border: 1px solid rgba(88, 130, 250, 0.72);
  border-radius: 18px;
  padding: 5px 10px;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45);
  color: #EAF1FF;
}
.island button {
  min-height: 24px;
  background: transparent;
  background-image: none;
  border: none;
  box-shadow: none;
  color: #EAF1FF;
  padding: 4px 7px;
  border-radius: 10px;
  min-height: 22px;
}
.island button:hover { background-color: rgba(88, 130, 250, 0.24); }
.brand-button { font-weight: 700; font-size: 13px; }
.workspace-btn { min-width: 24px; font-weight: 700; font-size: 12px; color: #9FB0D0; }
.island button.workspace-active { background-color: #5882FA; color: #FFFFFF; }
.island button.workspace-active:hover { background-color: #6E93FF; }
.title-label { color: #C9D6F5; font-size: 12px; margin-left: 4px; }
.clock-time { font-size: 19px; font-weight: 700; color: #FFFFFF; }
.clock-date { font-size: 10px; color: #9FB0D0; }
.status-btn { padding: 4px 8px; font-size: 12px; min-height: 24px; min-width: 44px; }
.power-btn { padding: 4px 7px; }
.dock {
  background-color: rgba(13, 19, 34, 0.93);
  border: 1px solid rgba(88, 130, 250, 0.80);
  border-radius: 24px;
  padding: 8px 14px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.58);
}
.dock-item {
  background: transparent;
  background-image: none;
  border: none;
  box-shadow: none;
  padding: 5px 9px;
  border-radius: 14px;
  min-width: 50px;
  min-height: 48px;
}
.dock-item:hover { background-color: rgba(88, 130, 250, 0.24); }
.dock-indicator { background-color: #5882FA; border-radius: 999px; min-height: 4px; min-width: 20px; }
.desktop-icon {
  background-color: rgba(13, 19, 34, 0.80);
  background-image: none;
  border: 1px solid rgba(88, 130, 250, 0.55);
  border-radius: 16px;
  padding: 12px 10px;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.40);
  color: #EAF1FF;
}
.desktop-icon:hover { background-color: rgba(20, 35, 74, 0.94); border-color: #5882FA; }
.desktop-icon.selected { background-color: rgba(56, 152, 236, 0.35); border: 1.5px solid rgba(96, 185, 255, 0.9); border-radius: 8px; box-shadow: 0 0 0 2px rgba(96, 185, 255, 0.55), 0 6px 18px rgba(0, 0, 0, 0.40); }
.rubberband, .rubberband-box { background-color: rgba(56, 152, 236, 0.22); border: 1.5px solid rgba(96, 185, 255, 0.95); border-radius: 4px; }
.desktop-icon-label { font-size: 12px; font-weight: 600; color: #EAF1FF; }
popover.desktop-menu { background: transparent; margin: 0; padding: 0; box-shadow: none; }
popover.desktop-menu > contents { background-color: #0D1322; border: 1px solid #5882FA; border-radius: 14px; padding: 6px; margin: 0; box-shadow: none; }
.desktop-menu button { min-width: 210px; padding: 9px 14px; border-radius: 9px; font-size: 13px; background: transparent; border: none; box-shadow: none; color: #EAF1FF; }
.desktop-menu button:hover { background-color: rgba(88, 130, 250, 0.26); }
.desktop-menu separator { background-color: rgba(88, 130, 250, 0.25); min-height: 1px; margin: 4px 6px; }
.launcher-window { background-color: #0D1322; color: #EAF1FF; border: 1px solid rgba(88,130,250,0.72); border-radius: 18px; }
.launcher-window button { background-image: none; background-color: #162035; border: 1px solid rgba(88, 130, 250, 0.35); border-radius: 10px; color: #EAF1FF; box-shadow: none; padding: 5px 10px; }
.launcher-window button:hover { background-color: #1E2D4F; border-color: #5882FA; }
.launcher-window button.launcher-cat.active { background-color: #5882FA; color: #FFFFFF; border-color: #5882FA; }
.launcher-title { font-size: 20px; font-weight: 700; color: #FFFFFF; }
.launcher-list { background: transparent; }
.launcher-list row { padding: 7px 8px; border-radius: 10px; margin: 2px 0; }
.launcher-list row:hover { background-color: rgba(88, 130, 250, 0.20); }
.launcher-list row:selected { background-color: rgba(88, 130, 250, 0.38); }
.launcher-name { font-weight: 600; color: #EAF1FF; }
.launcher-comment { font-size: 11px; color: #9FB0D0; }
entry.sura-search {
  background-color: rgba(20, 35, 74, 0.85);
  border: 1px solid rgba(88, 130, 250, 0.60);
  border-radius: 12px;
  color: #EAF1FF;
  padding: 8px 10px;
}
popover > contents { background-color: #0D1322; color: #EAF1FF; border: 1px solid rgba(88,130,250,0.6); }
popover button { background: transparent; color: #EAF1FF; border: none; box-shadow: none; padding: 8px 14px; border-radius: 8px; }
popover button:hover { background-color: rgba(88, 130, 250, 0.24); }
.launcher-cat { padding: 4px 12px; border-radius: 999px; font-size: 12px; font-weight: 600; }
.launcher-cat.active { background-color: #5882FA; color: #FFFFFF; }
.calc-result { background-color: rgba(88, 130, 250, 0.16); border: 1px solid rgba(88, 130, 250, 0.45); border-radius: 10px; padding: 8px 12px; font-size: 15px; font-weight: 700; color: #F8FAFC; }
"#;

fn css_for(accent: &str) -> String {
    let hex = accent.trim().trim_start_matches('#');
    let (r, g, b) = if hex.len() == 6 {
        (u8::from_str_radix(&hex[0..2], 16).unwrap_or(0x58),
         u8::from_str_radix(&hex[2..4], 16).unwrap_or(0x82),
         u8::from_str_radix(&hex[4..6], 16).unwrap_or(0xFA))
    } else { (0x58, 0x82, 0xFA) };
    let acc = format!("#{:02X}{:02X}{:02X}", r, g, b);
    CSS.replace("#5882FA", &acc)
        .replace("rgba(88, 130, 250,", &format!("rgba({}, {}, {},", r, g, b))
        .replace("rgba(88,130,250,", &format!("rgba({},{},{},", r, g, b))
}

fn config_path(name: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".to_string());
    format!("{}/.config/sura/{}", home, name)
}

fn read_config(name: &str) -> String {
    fs::read_to_string(config_path(name)).unwrap_or_default().trim().to_string()
}

fn favorites_path() -> String { config_path("favorites") }

fn load_favorites() -> HashSet<String> {
    fs::read_to_string(favorites_path()).unwrap_or_default()
        .lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

fn toggle_favorite(id: &str) {
    let mut favs = load_favorites();
    if favs.contains(id) { favs.remove(id); } else { favs.insert(id.to_string()); }
    let _ = fs::create_dir_all(std::path::Path::new(&config_path("favorites")).parent().unwrap_or(Path::new("/tmp")));
    let mut lines: Vec<String> = favs.into_iter().collect();
    lines.sort();
    let _ = fs::write(favorites_path(), lines.join("\n") + "\n");
    let _ = fs::write("/tmp/sura-shell-refresh-launcher", b"1");
}

fn eval_calc(input: &str) -> Option<f64> {
    struct P<'a> { s: &'a [u8], i: usize }
    impl<'a> P<'a> {
        fn ws(&mut self) { while self.i < self.s.len() && (self.s[self.i] as char).is_whitespace() { self.i += 1; } }
        fn expr(&mut self) -> Option<f64> {
            let mut v = self.term()?;
            loop {
                self.ws();
                let Some(&c) = self.s.get(self.i) else { break; };
                if c == b'+' { self.i += 1; v += self.term()?; }
                else if c == b'-' { self.i += 1; v -= self.term()?; }
                else { break; }
            }
            Some(v)
        }
        fn term(&mut self) -> Option<f64> {
            let mut v = self.factor()?;
            loop {
                self.ws();
                let Some(&c) = self.s.get(self.i) else { break; };
                if c == b'*' { self.i += 1; v *= self.factor()?; }
                else if c == b'/' { self.i += 1; let d = self.factor()?; if d == 0.0 { return None; } v /= d; }
                else if c == b'%' { self.i += 1; let d = self.factor()?; if d == 0.0 { return None; } v %= d; }
                else { break; }
            }
            Some(v)
        }
        fn factor(&mut self) -> Option<f64> {
            self.ws();
            let c = *self.s.get(self.i)?;
            if c == b'-' { self.i += 1; return Some(-self.factor()?); }
            if c == b'+' { self.i += 1; return self.factor(); }
            if c == b'(' { self.i += 1; let v = self.expr()?; self.ws(); if *self.s.get(self.i)? == b')' { self.i += 1; return Some(v); } return None; }
            let start = self.i;
            while self.i < self.s.len() && ((self.s[self.i] as char).is_ascii_digit() || self.s[self.i] == b'.') { self.i += 1; }
            if start == self.i { return None; }
            let txt = std::str::from_utf8(&self.s[start..self.i]).ok()?;
            txt.parse::<f64>().ok()
        }
    }
    let bytes = input.as_bytes();
    let mut p = P { s: bytes, i: 0 };
    let v = p.expr()?;
    p.ws();
    if p.i != bytes.len() || !v.is_finite() { return None; }
    Some(v)
}

fn fmt_calc(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) }
    else { let s = format!("{:.6}", v); s.trim_end_matches('0').trim_end_matches('.').to_string() }
}

fn spawn_detached(cmd: &str) {
    let _ = Command::new("sh")
        .arg("-c")
        .arg(format!("nohup {} >/dev/null 2>&1 &", cmd))
        .status();
}

fn spawn_bin(bin: &str) {
    if Path::new(&format!("/usr/bin/{}", bin)).exists() {
        spawn_detached(&format!("/usr/bin/{}", bin));
    } else {
        spawn_detached(bin);
    }
}

fn resolve_icon_path(icon: &str) -> Option<String> {
    if icon.contains('/') {
        if Path::new(icon).exists() { return Some(icon.to_string()); }
        return None;
    }
    let sizes = ["scalable", "48x48", "32x32", "24x24", "16x16", "64x64", "128x128"];
    for base in ["/usr/share/icons/hicolor", "/usr/share/pixmaps"] {
        for size in sizes {
            for ext in ["svg", "png", "xpm"] {
                let p = format!("{}/{}/apps/{}.{}", base, size, icon, ext);
                if Path::new(&p).exists() { return Some(p); }
            }
        }
    }
    for ext in ["svg", "png", "xpm"] {
        let p = format!("/usr/share/pixmaps/{}.{}", icon, ext);
        if Path::new(&p).exists() { return Some(p); }
    }
    None
}

fn icon_widget(path: &str, size: i32) -> Image {
    if let Some(p) = resolve_icon_path(path) {
        let img = Image::from_file(p);
        img.set_pixel_size(size);
        img
    } else if Path::new(path).exists() {
        let img = Image::from_file(path);
        img.set_pixel_size(size);
        img
    } else {
        let img = Image::from_icon_name(path);
        img.set_pixel_size(size);
        img
    }
}

// ------------------------- Desktop icons -------------------------

const DESK_CELL_W: i32 = 116;
const DESK_CELL_H: i32 = 124;
const DESK_X0: i32 = 24;
const DESK_Y0: i32 = 80;

#[derive(Clone)]
struct DeskIcon {
    id: String,
    label: String,
    icon: String,
    kind: String,
    target: String,
}

struct DeskState {
    fixed: gtk4::Fixed,
    icons: RefCell<Vec<(String, GtkBox)>>,
    positions: RefCell<HashMap<String, (i32, i32)>>,
    selected: RefCell<HashSet<String>>,
    screen_w: i32,
    screen_h: i32,
    rubber: DrawingArea,
    current_ctx_icon: RefCell<Option<String>>,
    icon_menu_box: RefCell<Option<GtkBox>>,
    ctx_open: RefCell<Option<Button>>,
    ctx_props: RefCell<Option<Button>>,
    ctx_rename: RefCell<Option<Button>>,
    ctx_delete: RefCell<Option<Button>>,
}

fn desktop_dir_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".to_string());
    PathBuf::from(home).join("Desktop")
}

fn load_desk_icons() -> Vec<DeskIcon> {
    let mut v = vec![
        DeskIcon {
            id: "installer".into(),
            label: "Install VolgaOS 1.0 Beta \"Lada\"".into(),
            icon: "/usr/share/icons/hicolor/scalable/apps/volga-os.svg".into(),
            kind: "app".into(),
            target: "/usr/bin/calamares-install-debian".into(),
        },
        DeskIcon {
            id: "vterminal".into(),
            label: "VTerminal".into(),
            icon: "/usr/share/icons/hicolor/scalable/apps/vterminal.svg".into(),
            kind: "app".into(),
            target: "vterminal".into(),
        },
        DeskIcon {
            id: "files".into(),
            label: "Files".into(),
            icon: "/usr/share/icons/hicolor/scalable/apps/volga-files.svg".into(),
            kind: "app".into(),
            target: "volga-files".into(),
        },
        DeskIcon {
            id: "settings".into(),
            label: "Settings".into(),
            icon: "/usr/share/icons/hicolor/scalable/apps/volga-settings.svg".into(),
            kind: "app".into(),
            target: "volga-settings".into(),
        },
    ];
    let dir = desktop_dir_path();
    let _ = fs::create_dir_all(&dir);
    if let Ok(rd) = fs::read_dir(&dir) {
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            let is_dir = p.is_dir();
            v.push(DeskIcon {
                id: format!("file:{}", name),
                label: name,
                icon: if is_dir { "folder".to_string() } else { "text-x-generic".to_string() },
                kind: if is_dir { "folder".into() } else { "file".into() },
                target: p.to_string_lossy().to_string(),
            });
        }
    }
    v
}

fn load_desk_positions() -> HashMap<String, (i32, i32)> {
    let txt = fs::read_to_string(config_path("desktop-icons.json")).unwrap_or_default();
    let chars: Vec<char> = txt.chars().collect();
    let mut map = HashMap::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '"' {
            i += 1;
            let mut key = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                }
                key.push(chars[i]);
                i += 1;
            }
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && chars[i] == ':' {
                i += 1;
                while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '[') {
                    i += 1;
                }
                let mut n1 = String::new();
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '-') {
                    n1.push(chars[i]);
                    i += 1;
                }
                while i < chars.len() && (chars[i].is_whitespace() || chars[i] == ',') {
                    i += 1;
                }
                let mut n2 = String::new();
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '-') {
                    n2.push(chars[i]);
                    i += 1;
                }
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                i += 1;
                if !key.is_empty() {
                    if let (Ok(x), Ok(y)) = (n1.parse::<i32>(), n2.parse::<i32>()) {
                        map.insert(key, (x, y));
                    }
                }
                continue;
            }
        }
        i += 1;
    }
    map
}

fn save_desk_positions(map: &HashMap<String, (i32, i32)>) {
    let mut keys: Vec<&String> = map.keys().collect();
    keys.sort();
    let mut s = String::from("{\n");
    for (n, k) in keys.iter().enumerate() {
        let esc = k.replace('\\', "\\\\").replace('"', "\\\"");
        let (x, y) = map[*k];
        s.push_str(&format!(
            "  \"{}\": [{}, {}]{}\n",
            esc,
            x,
            y,
            if n + 1 == keys.len() { "" } else { "," }
        ));
    }
    s.push_str("}\n");
    let path = config_path("desktop-icons.json");
    if let Some(p) = Path::new(&path).parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(&path, s);
}

fn desk_cell_default(st: &DeskState, index: usize) -> (i32, i32) {
    let usable_h = (st.screen_h - DESK_Y0 - 110).max(DESK_CELL_H);
    let rows = (usable_h / DESK_CELL_H).max(1) as usize;
    let col = (index / rows) as i32;
    let row = (index % rows) as i32;
    (DESK_X0 + col * DESK_CELL_W, DESK_Y0 + row * DESK_CELL_H)
}

fn desk_snap(st: &DeskState, x: f64, y: f64) -> (i32, i32) {
    let max_cols = ((st.screen_w - DESK_X0 - 110) / DESK_CELL_W).max(0);
    let max_rows = ((st.screen_h - DESK_Y0 - 124) / DESK_CELL_H).max(0);
    let cx = (((x - DESK_X0 as f64) / DESK_CELL_W as f64).round() as i32).clamp(0, max_cols);
    let cy = (((y - DESK_Y0 as f64) / DESK_CELL_H as f64).round() as i32).clamp(0, max_rows);
    (DESK_X0 + cx * DESK_CELL_W, DESK_Y0 + cy * DESK_CELL_H)
}

fn desk_icon_widget(st: &Rc<DeskState>, id: &str) -> Option<GtkBox> {
    st.icons.borrow().iter().find(|(i, _)| i == id).map(|(_, b)| b.clone())
}

fn desk_select_only(st: &Rc<DeskState>, id: &str) {
    {
        let mut sel = st.selected.borrow_mut();
        sel.clear();
        sel.insert(id.to_string());
    }
    let icons: Vec<(String, GtkBox)> = st.icons.borrow().clone();
    let selected: HashSet<String> = st.selected.borrow().clone();
    for (i, b) in &icons {
        if selected.contains(i) {
            b.add_css_class("selected");
        } else {
            b.remove_css_class("selected");
        }
    }
}

fn desk_toggle_select(st: &Rc<DeskState>, id: &str) {
    {
        let mut sel = st.selected.borrow_mut();
        if sel.contains(id) { sel.remove(id); } else { sel.insert(id.to_string()); }
    }
    let icons: Vec<(String, GtkBox)> = st.icons.borrow().clone();
    let selected: HashSet<String> = st.selected.borrow().clone();
    for (i, b) in &icons {
        if selected.contains(i) {
            b.add_css_class("selected");
        } else {
            b.remove_css_class("selected");
        }
    }
}

fn desk_clear_selection(st: &Rc<DeskState>) {
    st.selected.borrow_mut().clear();
    let icons: Vec<(String, GtkBox)> = st.icons.borrow().clone();
    for (_, b) in &icons {
        b.remove_css_class("selected");
    }
}

fn desk_hide_icon_menu(st: &Rc<DeskState>) {
    if let Some(b) = st.icon_menu_box.borrow().clone() {
        if b.parent().is_some() {
            st.fixed.remove(&b);
        }
        b.set_visible(false);
    }
}

fn desk_select_rect(st: &Rc<DeskState>, x1: f64, y1: f64, x2: f64, y2: f64) {
    let (rx, ry, rw, rh) = if x1 <= x2 && y1 <= y2 {
        (x1, y1, x2 - x1, y2 - y1)
    } else if x1 <= x2 {
        (x1, y2, x2 - x1, y1 - y2)
    } else if y1 <= y2 {
        (x2, y1, x1 - x2, y2 - y1)
    } else {
        (x2, y2, x1 - x2, y1 - y2)
    };
    let icons: Vec<(String, GtkBox)> = st.icons.borrow().clone();
    let pos: HashMap<String, (i32, i32)> = st.positions.borrow().clone();
    let mut new_sel: HashSet<String> = HashSet::new();
    for (i, _) in &icons {
        if let Some(p) = pos.get(i) {
            let cx = p.0 as f64 + 48.0;
            let cy = p.1 as f64 + 40.0;
            if cx >= rx && cx <= rx + rw && cy >= ry && cy <= ry + rh {
                new_sel.insert(i.clone());
            }
        }
    }
    *st.selected.borrow_mut() = new_sel;
    let selected: HashSet<String> = st.selected.borrow().clone();
    for (i, b) in &icons {
        if selected.contains(i) {
            b.add_css_class("selected");
        } else {
            b.remove_css_class("selected");
        }
    }
}

fn desk_launch(icon: &DeskIcon) {
    match icon.kind.as_str() {
        "app" => {
            if Path::new(&icon.target).exists() {
                spawn_detached(&icon.target);
            } else {
                spawn_bin(&icon.target);
            }
        }
        "folder" => {
            let q = icon.target.replace('\'', "'\\''");
            if Path::new("/usr/bin/volga-files").exists() {
                spawn_detached(&format!("/usr/bin/volga-files '{}'", q));
            } else {
                spawn_detached(&format!("xdg-open '{}'", q));
            }
        }
        _ => {
            let q = icon.target.replace('\'', "'\\''");
            spawn_detached(&format!("xdg-open '{}'", q));
        }
    }
}

fn desk_arrange(st: &Rc<DeskState>) {
    let ids: Vec<String> = st.icons.borrow().iter().map(|(i, _)| i.clone()).collect();
    {
        let mut pos = st.positions.borrow_mut();
        for (idx, id) in ids.iter().enumerate() {
            pos.insert(id.clone(), desk_cell_default(st, idx));
        }
        save_desk_positions(&pos);
    }
    let icons: Vec<(String, GtkBox)> = st.icons.borrow().clone();
    let pos: HashMap<String, (i32, i32)> = st.positions.borrow().clone();
    for (id, b) in &icons {
        if let Some(p) = pos.get(id) {
            st.fixed.move_(b, p.0 as f64, p.1 as f64);
        }
    }
}

fn desk_create_folder() -> Option<String> {
    let dir = desktop_dir_path();
    let _ = fs::create_dir_all(&dir);
    for n in 1..1000 {
        let name = if n == 1 { "New folder".to_string() } else { format!("New folder {}", n) };
        let p = dir.join(&name);
        if !p.exists() {
            return if fs::create_dir(&p).is_ok() { Some(name) } else { None };
        }
    }
    None
}

fn desk_refresh(st: &Rc<DeskState>) {
    while let Some(c) = st.fixed.first_child() {
        st.fixed.remove(&c);
    }
    st.icons.borrow_mut().clear();
    st.selected.borrow_mut().clear();
    let list = load_desk_icons();
    let mut pos = load_desk_positions();
    for (idx, icon) in list.iter().enumerate() {
        let p = pos.get(&icon.id).copied().unwrap_or_else(|| desk_cell_default(st, idx));
        pos.insert(icon.id.clone(), p);
        // A plain box (not a GtkButton) is used so our own drag/click gestures
        // do not compete with the button's built-in click gesture.
        let btn = GtkBox::new(Orientation::Vertical, 6);
        btn.add_css_class("desktop-icon");
        btn.set_can_target(true);
        btn.set_focusable(true);
        btn.set_tooltip_text(Some(match icon.kind.as_str() {
            "app" => "Double click to launch",
            _ => "Double click to open",
        }));
        let img = if icon.icon.contains('/') {
            icon_widget(&icon.icon, 48)
        } else {
            let im = Image::from_icon_name(&icon.icon);
            im.set_pixel_size(48);
            im
        };
        img.set_halign(Align::Center);
        btn.append(&img);
        let lbl = Label::new(Some(&icon.label));
        lbl.add_css_class("desktop-icon-label");
        lbl.set_halign(Align::Center);
        lbl.set_justify(gtk4::Justification::Center);
        lbl.set_max_width_chars(14);
        lbl.set_wrap(true);
        lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        lbl.set_lines(2);
        btn.append(&lbl);
        btn.set_size_request(96, -1);

        // Gesture: single click selects, double click opens, drag moves (group if multi).
        let click = gtk4::GestureClick::new();
        click.set_button(1);
        let last_click: Rc<RefCell<Option<Instant>>> = Rc::new(RefCell::new(None));
        {
            let st_d = st.clone();
            let id = icon.id.clone();
            let icon_c = icon.clone();
            let last_click_c = last_click.clone();
            click.connect_pressed(move |_, n_press, _, _| {
                let now = Instant::now();
                let last = *last_click_c.borrow();
                let is_double = matches!(last, Some(t) if now.duration_since(t) < Duration::from_millis(450)) || n_press >= 2;
                if is_double {
                    *last_click_c.borrow_mut() = None;
                    desk_launch(&icon_c);
                    return;
                }
                *last_click_c.borrow_mut() = Some(now);
                desk_select_only(&st_d, &id);
            });
        }

        // Right-click context menu per icon/folder.
        let rclick = gtk4::GestureClick::new();
        rclick.set_button(3);
        {
            let st_d = st.clone();
            let id = icon.id.clone();
            let btn_c = btn.clone();
            rclick.connect_pressed(move |gesture, _, x, y| {
                gesture.set_state(gtk4::EventSequenceState::Claimed);
                desk_select_only(&st_d, &id);
                *st_d.current_ctx_icon.borrow_mut() = Some(id.clone());
                let kind = if id.starts_with("file:") {
                    let name = id.trim_start_matches("file:");
                    let p = desktop_dir_path().join(name);
                    if p.is_dir() { "folder" } else { "file" }
                } else { "app" };
                let ob = st_d.ctx_open.borrow().clone();
                let pb = st_d.ctx_props.borrow().clone();
                let rb = st_d.ctx_rename.borrow().clone();
                let db = st_d.ctx_delete.borrow().clone();
                if let (Some(ob), Some(pb), Some(rb), Some(db)) = (ob, pb, rb, db) {
                    if kind == "folder" {
                        ob.set_label("Open folder");
                        pb.set_label("Folder properties");
                        rb.set_label("Rename folder");
                        db.set_label("Delete folder");
                    } else if kind == "app" {
                        ob.set_label("Open");
                        pb.set_label("About shortcut / Properties");
                        rb.set_label("Rename");
                        db.set_label("Delete shortcut");
                    } else {
                        ob.set_label("Open");
                        pb.set_label("Properties");
                        rb.set_label("Rename");
                        db.set_label("Delete");
                    }
                }
                let alloc = btn_c.allocation();
                let fx = alloc.x() as f64 + x;
                let fy = alloc.y() as f64 + y;
                let menu_w = 220.0;
                let menu_h = 200.0;
                let mut px = fx;
                let mut py = fy;
                if px + menu_w > st_d.screen_w as f64 { px = (st_d.screen_w as f64 - menu_w).max(0.0); }
                if py + menu_h > st_d.screen_h as f64 { py = (st_d.screen_h as f64 - menu_h).max(0.0); }
                desk_hide_icon_menu(&st_d);
                st_d.fixed.realize();
                if let Some(mbox) = st_d.icon_menu_box.borrow().clone() {
                    if mbox.parent().is_some() {
                        st_d.fixed.remove(&mbox);
                    }
                    mbox.set_visible(true);
                    st_d.fixed.put(&mbox, px, py);
                }
            });
        }
        btn.add_controller(rclick);

        // Drag gesture
        let drag = gtk4::GestureDrag::new();
        drag.set_button(1);
        // Store drag start positions of selected icons at drag_begin.
        let drag_starts: Rc<RefCell<HashMap<String,(i32,i32)>>> = Rc::new(RefCell::new(HashMap::new()));
        {
            let st_d = st.clone();
            let id = icon.id.clone();
            let ds = drag_starts.clone();
            drag.connect_drag_begin(move |_, x, y| {
                if !st_d.selected.borrow().contains(&id) {
                    desk_select_only(&st_d, &id);
                }
                let selected_ids: Vec<String> = st_d.selected.borrow().iter().cloned().collect();
                let mut map = HashMap::new();
                {
                    let pos = st_d.positions.borrow();
                    for sid in &selected_ids {
                        if let Some(p) = pos.get(sid) {
                            map.insert(sid.clone(), *p);
                        }
                    }
                }
                if map.is_empty() {
                    let cur = st_d.positions.borrow().get(&id).copied().unwrap_or((DESK_X0, DESK_Y0));
                    map.insert(id.clone(), cur);
                }
                *ds.borrow_mut() = map;
                let _ = (x, y);
            });
        }
        {
            let st_d = st.clone();
            let ds = drag_starts.clone();
            drag.connect_drag_update(move |_, ox, oy| {
                let starts = ds.borrow().clone();
                for (sid, (sx, sy)) in starts.iter() {
                    let nx = (*sx as f64 + ox).round() as i32;
                    let ny = (*sy as f64 + oy).round() as i32;
                    let ny = ny.max(DESK_Y0);
                    st_d.positions.borrow_mut().insert(sid.clone(), (nx, ny));
                    let btn = st_d.icons.borrow().iter().find(|(i, _)| *i == *sid).map(|(_, b)| b.clone());
                    if let Some(b) = btn {
                        st_d.fixed.move_(&b, nx as f64, ny as f64);
                    }
                }
            });
        }
        {
            let st_d = st.clone();
            let ds = drag_starts.clone();
            drag.connect_drag_end(move |_, ox, oy| {
                let starts = ds.borrow().clone();
                let mut snapped_list: Vec<(String, (i32, i32))> = Vec::new();
                for sid in starts.keys() {
                    if let Some((sx, sy)) = st_d.positions.borrow().get(sid).copied() {
                        let snapped = desk_snap(&st_d, sx as f64, sy as f64);
                        snapped_list.push((sid.clone(), snapped));
                    }
                }
                for (sid, snapped) in &snapped_list {
                    st_d.positions.borrow_mut().insert(sid.clone(), *snapped);
                    let btn = st_d.icons.borrow().iter().find(|(i, _)| *i == *sid).map(|(_, b)| b.clone());
                    if let Some(b) = btn {
                        st_d.fixed.move_(&b, snapped.0 as f64, snapped.1 as f64);
                    }
                }
                let _ = (ox, oy);
                save_desk_positions(&st_d.positions.borrow());
            });
        }

        btn.add_controller(drag);
        btn.add_controller(click);
        st.fixed.put(&btn, p.0 as f64, p.1 as f64);

        st.icons.borrow_mut().push((icon.id.clone(), btn));
    }
    save_desk_positions(&pos);
    *st.positions.borrow_mut() = pos;
    // Re-add the rubberband overlay (desk_refresh cleared all fixed children).
    st.rubber.set_opacity(0.0);
    st.rubber.set_size_request(0, 0);
    st.fixed.put(&st.rubber, 0.0, 0.0);
}

// ------------------------- X11 / EWMH helper -------------------------

struct X11 {
    conn: RustConnection,
    root: XWindow,
    screen_w: u16,
    screen_h: u16,
}

impl X11 {
    fn new() -> Option<Self> {
        let (conn, n) = RustConnection::connect(None).ok()?;
        let (root, w, h) = {
            let screen = conn.setup().roots.get(n)?;
            (screen.root, screen.width_in_pixels, screen.height_in_pixels)
        };
        Some(Self {
            conn,
            root,
            screen_w: w,
            screen_h: h,
        })
    }

    fn atom(&self, name: &str) -> Option<Atom> {
        self.conn
            .intern_atom(false, name.as_bytes())
            .ok()?
            .reply()
            .ok()
            .map(|r| r.atom)
    }

    fn prop32(&self, win: XWindow, prop: &str) -> Vec<u32> {
        let Some(atom) = self.atom(prop) else { return Vec::new() };
        self.conn
            .get_property(false, win, atom, AtomEnum::ANY, 0, 1024)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    fn root_cardinal(&self, prop: &str) -> u32 {
        self.prop32(self.root, prop).first().copied().unwrap_or(0)
    }

    fn active_window(&self) -> Option<XWindow> {
        self.prop32(self.root, "_NET_ACTIVE_WINDOW")
            .first()
            .copied()
            .filter(|&w| w != 0)
    }

    fn client_list(&self) -> Vec<XWindow> {
        self.prop32(self.root, "_NET_CLIENT_LIST")
    }

    fn window_title(&self, win: XWindow) -> String {
        let net_name = self.atom("_NET_WM_NAME");
        let utf8 = self.atom("UTF8_STRING");
        if let (Some(n), Some(u)) = (net_name, utf8) {
            if let Ok(c) = self.conn.get_property(false, win, n, u, 0, 1024) {
                if let Ok(r) = c.reply() {
                    if !r.value.is_empty() {
                        return String::from_utf8_lossy(&r.value).to_string();
                    }
                }
            }
        }
        if let Ok(c) =
            self.conn
                .get_property(false, win, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 1024)
        {
            if let Ok(r) = c.reply() {
                if !r.value.is_empty() {
                    return String::from_utf8_lossy(&r.value).to_string();
                }
            }
        }
        String::new()
    }

    fn window_class(&self, win: XWindow) -> String {
        if let Ok(c) =
            self.conn
                .get_property(false, win, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
        {
            if let Ok(r) = c.reply() {
                return String::from_utf8_lossy(&r.value).to_lowercase();
            }
        }
        String::new()
    }

    fn find_window(&self, aliases: &[&str]) -> Option<XWindow> {
        for w in self.client_list() {
            let class = self.window_class(w);
            let title = self.window_title(w).to_lowercase();
            for a in aliases {
                let a = a.to_lowercase();
                if class.contains(&a) || title.contains(&a) {
                    return Some(w);
                }
            }
        }
        None
    }

    fn send_root_message(&self, atom_name: &str, data: [u32; 5]) {
        if let Some(atom) = self.atom(atom_name) {
            let ev = ClientMessageEvent::new(32, self.root, atom, data);
            let _ = self.conn.send_event(
                false,
                self.root,
                EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
                ev,
            );
            let _ = self.conn.flush();
        }
    }

    fn activate_window(&self, win: XWindow) {
        self.send_root_message("_NET_ACTIVE_WINDOW", [win, 2, CURRENT_TIME, 0, 0]);
    }

    fn switch_desktop(&self, desktop: u32) {
        self.send_root_message("_NET_CURRENT_DESKTOP", [desktop, CURRENT_TIME, 0, 0, 0]);
    }

    fn find_window_by_title(&self, title: &str) -> Option<XWindow> {
        find_shell_window(&self.conn, self.root, title)
    }

    fn pointer_info(&self) -> Option<(i16, i16, XWindow, u16)> {
        let r = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some((r.root_x, r.root_y, r.child, r.mask.bits()))
    }

    fn window_rect(&self, win: XWindow) -> Option<(i16, i16, u16, u16)> {
        let g = self.conn.get_geometry(win).ok()?.reply().ok()?;
        Some((g.x, g.y, g.width, g.height))
    }

    #[allow(dead_code)]
    fn set_window_type(&self, title: &str, type_name: &str) {
        let Some(type_atom) = self.atom("_NET_WM_WINDOW_TYPE") else { return };
        let Some(specific) = self.atom(type_name) else { return };
        let Ok(cookie) = self.conn.query_tree(self.root) else { return };
        let Ok(tree) = cookie.reply() else { return };
        for w in tree.children {
            let t = self.window_title(w);
            if t == title {
                let _ = self.conn.change_property32(
                    PropMode::REPLACE,
                    w,
                    type_atom,
                    AtomEnum::ATOM,
                    &[specific],
                );
                let _ = self.conn.flush();
                return;
            }
        }
    }
}

// Find a window by exact title (shell windows are top-level).
fn find_shell_window(conn: &RustConnection, root: XWindow, title: &str) -> Option<XWindow> {
    let tree = conn.query_tree(root).ok()?.reply().ok()?;
    for w in tree.children {
        if let Ok(c) = conn.get_property(false, w, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 256) {
            if let Ok(r) = c.reply() {
                if String::from_utf8_lossy(&r.value) == title {
                    return Some(w);
                }
            }
        }
    }
    None
}

// ------------------------- Applications / launcher -------------------------

#[derive(Clone)]
struct AppEntry {
    id: String,
    name: String,
    comment: String,
    exec: String,
    icon: String,
    categories: String,
}

fn clean_exec(exec: &str) -> String {
    let mut out = Vec::new();
    for part in exec.split_whitespace() {
        if part.starts_with('%') {
            continue;
        }
        if part == "%u" || part == "%U" || part == "%f" || part == "%F" || part == "%i" || part == "%c" || part == "%k" {
            continue;
        }
        out.push(part);
    }
    out.join(" ")
}

fn parse_desktop_file(path: &Path) -> Option<AppEntry> {
    let text = fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = String::new();
    let mut name_ru = String::new();
    let mut comment = String::new();
    let mut comment_ru = String::new();
    let mut exec = String::new();
    let mut icon = String::new();
    let mut typ = String::new();
    let mut no_display = false;
    let mut hidden = false;
    let mut categories = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.starts_with('#') || !line.contains('=') {
            continue;
        }
        let (k, v) = line.split_once('=')?;
        let k = k.trim();
        let v = v.trim().to_string();
        match k {
            "Name" => name = v,
            "Name[ru]" => name_ru = v,
            "Comment" => comment = v,
            "Comment[ru]" => comment_ru = v,
            "Exec" => exec = v,
            "Icon" => icon = v,
            "Type" => typ = v,
            "NoDisplay" => no_display = v.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = v.eq_ignore_ascii_case("true"),
            "Categories" => categories = v.to_lowercase(),
            _ => {}
        }
    }
    if hidden || no_display || typ != "Application" || exec.is_empty() {
        return None;
    }
    let display_name = if !name_ru.is_empty() { name_ru } else { name };
    let display_comment = if !comment_ru.is_empty() { comment_ru } else { comment };
    let tech = format!("{} {} {} {} {}", display_name, display_comment, exec, icon, categories).to_lowercase();
    for bad in ["ladspa", "lv2", "spectrum analyzer", "a/b tester", "lsp-plugins", "calf", "zam-plugins"] {
        if tech.contains(bad) { return None; }
    }
    let id = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    if display_name.is_empty() {
        return None;
    }
    Some(AppEntry {
        id,
        name: display_name,
        comment: display_comment,
        exec: clean_exec(&exec),
        icon: if icon.is_empty() { "application-x-executable".to_string() } else { icon },
        categories,
    })
}

fn load_apps() -> Vec<AppEntry> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".to_string());
    let dirs = [
        "/usr/share/applications".to_string(),
        "/usr/local/share/applications".to_string(),
        format!("{}/.local/share/applications", home),
    ];
    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
            if !seen.insert(fname) {
                continue;
            }
            if let Some(app) = parse_desktop_file(&p) {
                apps.push(app);
            }
        }
    }
    let favs = load_favorites();
    apps.sort_by(|a, b| {
        let fa = favs.contains(&a.id); let fb = favs.contains(&b.id);
        fb.cmp(&fa).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps
}

// ------------------------- Dock apps -------------------------

struct DockApp {
    bin: &'static str,
    label: &'static str,
    icon: &'static str,
    aliases: &'static [&'static str],
}

const DOCK_APPS: [DockApp; 6] = [
    DockApp {
        bin: "vterminal",
        label: "VTerminal",
        icon: "/usr/share/icons/hicolor/scalable/apps/vterminal.svg",
        aliases: &["vterminal", "terminal"],
    },
    DockApp {
        bin: "volga-files",
        label: "Files",
        icon: "/usr/share/icons/hicolor/scalable/apps/volga-files.svg",
        aliases: &["volga-files", "files"],
    },
    DockApp {
        bin: "volga-settings",
        label: "Settings",
        icon: "/usr/share/icons/hicolor/scalable/apps/volga-settings.svg",
        aliases: &["volga-settings", "settings"],
    },
    DockApp {
        bin: "volga-monitor",
        label: "Monitor",
        icon: "/usr/share/icons/hicolor/scalable/apps/volga-monitor.svg",
        aliases: &["volga-monitor", "monitor"],
    },
    DockApp {
        bin: "volga-notes",
        label: "Notes",
        icon: "/usr/share/icons/hicolor/scalable/apps/volga-notes.svg",
        aliases: &["volga-notes", "notes"],
    },
    DockApp {
        bin: "volzhskiy-ota",
        label: "Volzhskiy OTA",
        icon: "/usr/share/icons/hicolor/scalable/apps/volzhskiy-ota.svg",
        aliases: &["volzhskiy-ota", "ota"],
    },
];

// ------------------------- Shell state -------------------------

struct Shell {
    x11: Option<X11>,
    _desktop: Window,
    _panel: Window,
    _dock: Window,
    launcher: Window,
    desktop_picture: Picture,
    css_provider: gtk4::CssProvider,
    search: SearchEntry,
    calc_lbl: Label,
    list: ListBox,
    apps: Vec<AppEntry>,
    cat: String,
    query: String,
    calc_result: Option<String>,
    launcher_xid: Option<XWindow>,
    btn_was_down: bool,
    current_wallpaper: String,
    current_accent: String,
    time_lbl: Label,
    date_lbl: Label,
    title_lbl: Label,
    ws_btns: Vec<Button>,
    cat_btns: Vec<(String, Button)>,
    dock_indicators: Vec<GtkBox>,
    battery_lbl: Label,
    network_lbl: Label,
    volume_lbl: Label,
    layout_btn: Button,
}

impl Shell {
    fn toggle_launcher(&mut self) {
        if self.launcher.is_visible() {
            self.launcher.hide();
            self.calc_lbl.set_visible(false);
        } else {
            self.refresh_launcher();
            self.launcher.present();
            // The click that opened the launcher must not count as a click outside it.
            self.btn_was_down = true;
            self.search.set_text("");
            self.calc_lbl.set_visible(false);
            self.calc_result = None;
            self.query.clear();
            self.filter_launcher("");
            self.search.grab_focus();
            let s = self.search.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(90), move || {
                s.grab_focus();
            });
            if let Some(x) = &self.x11 {
                self.launcher_xid = x.find_window_by_title("Sura Launcher");
            }
        }
    }

    fn refresh_launcher(&mut self) {
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child);
        }
        self.apps = load_apps();
        let favs = load_favorites();
        for app in &self.apps {
            let row = ListBoxRow::new();
            let h = GtkBox::new(Orientation::Horizontal, 10);
            h.set_margin_top(2);
            h.set_margin_bottom(2);
            let icon = if app.icon.contains('/') {
                icon_widget(&app.icon, 30)
            } else {
                let img = Image::from_icon_name(&app.icon);
                img.set_pixel_size(30);
                img
            };
            h.append(&icon);
            let v = GtkBox::new(Orientation::Vertical, 0);
            v.set_hexpand(true);
            let name = Label::new(Some(&app.name));
            name.add_css_class("launcher-name");
            name.set_halign(Align::Start);
            v.append(&name);
            if !app.comment.is_empty() {
                let c = Label::new(Some(&app.comment));
                c.add_css_class("launcher-comment");
                c.set_halign(Align::Start);
                c.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                c.set_max_width_chars(52);
                v.append(&c);
            }
            h.append(&v);
            let is_fav = favs.contains(&app.id);
            let star = Button::with_label(if is_fav { "★" } else { "☆" });
            star.add_css_class("flat");
            star.set_tooltip_text(Some(if is_fav { "Remove from favorites" } else { "Pin to favorites" }));
            let id = app.id.clone();
            star.connect_clicked(move |_| {
                toggle_favorite(&id);
            });
            h.append(&star);
            row.set_child(Some(&h));
            let hay = format!("{} {} {} {}", app.name, app.comment, app.exec, app.categories).to_lowercase();
            row.set_widget_name(&hay);
            self.list.append(&row);
        }
    }

    fn filter_launcher(&mut self, query: &str) {
        self.query = query.to_string();
        let q = query.trim().to_lowercase();
        // Built-in quick calculator: "= 256 * 16"
        self.calc_result = None;
        if let Some(expr) = q.strip_prefix('=') {
            if let Some(val) = eval_calc(expr) {
                let res = fmt_calc(val);
                self.calc_result = Some(res.clone());
                self.calc_lbl.set_text(&format!("= {}   ·   Enter to copy result", res));
                self.calc_lbl.set_visible(true);
            } else if !expr.trim().is_empty() {
                self.calc_lbl.set_text("= expression error");
                self.calc_lbl.set_visible(true);
            } else {
                self.calc_lbl.set_visible(false);
            }
        } else {
            self.calc_lbl.set_visible(false);
        }
        let cat = self.cat.clone();
        let mut child = self.list.first_child();
        let mut idx = 0usize;
        while let Some(w) = child {
            if let Some(row) = w.downcast_ref::<ListBoxRow>() {
                let hay = row.widget_name().to_lowercase();
                let cats = self.apps.get(idx).map(|a| a.categories.clone()).unwrap_or_default();
                let cat_ok = match cat.as_str() {
                    "system" => ["system", "settings", "utility", "development", "monitor", "terminalemulator"].iter().any(|c| cats.contains(c)),
                    "internet" => ["network", "web", "email", "instantmessaging", "chat", "browser"].iter().any(|c| cats.contains(c)),
                    "games" => cats.contains("game"),
                    "media" => ["audio", "video", "graphics", "image", "photography", "player", "audiovideo", "multimedia", "recorder"].iter().any(|c| cats.contains(c)),
                    _ => true,
                };
                let q_ok = q.is_empty() || q.starts_with('=') || hay.contains(&q);
                row.set_visible(cat_ok && q_ok);
                idx += 1;
                child = row.next_sibling();
            } else {
                child = w.next_sibling();
            }
        }
    }

    fn tick_config(&mut self) {
        let wp = read_config("wallpaper");
        if !wp.is_empty() && wp != self.current_wallpaper && Path::new(&wp).exists() {
            self.desktop_picture.set_filename(Some(&wp));
            self.current_wallpaper = wp;
        }
        let accent = read_config("accent");
        if !accent.is_empty() && accent != self.current_accent {
            let css = css_for(&accent);
            self.css_provider.load_from_data(&css);
            self.current_accent = accent;
        }
    }

    fn launch_index(&mut self, idx: usize) {
        if let Some(app) = self.apps.get(idx) {
            let exec = app.exec.clone();
            self.launcher.hide();
            spawn_detached(&exec);
        }
    }

    fn tick_clock(&self) {
        if let Ok(dt) = glib::DateTime::now_local() {
            let fmt = if read_config("time24") == "12" { "%I:%M %p" } else { "%H:%M" };
            if let Ok(t) = dt.format(fmt) {
                self.time_lbl.set_text(&t);
            }
            if let Ok(d) = dt.format("%d.%m.%Y") {
                self.date_lbl.set_text(&d);
            }
        }
    }

    // Cheap X11-only refresh: workspace indicator, active window title, dock dots.
    fn tick_quick(&self) {
        if let Some(x11) = &self.x11 {
            let cur = x11.root_cardinal("_NET_CURRENT_DESKTOP");
            for (i, b) in self.ws_btns.iter().enumerate() {
                if i as u32 == cur {
                    b.add_css_class("workspace-active");
                } else {
                    b.remove_css_class("workspace-active");
                }
            }
            let title = x11
                .active_window()
                .map(|w| x11.window_title(w))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Sura UI".to_string());
            let short: String = if title.chars().count() > 38 {
                let mut s: String = title.chars().take(36).collect();
                s.push_str("…");
                s
            } else {
                title
            };
            self.title_lbl.set_text(&short);

            for (i, app) in DOCK_APPS.iter().enumerate() {
                let running = x11.find_window(app.aliases).is_some();
                if let Some(ind) = self.dock_indicators.get(i) {
                    ind.set_opacity(if running { 1.0 } else { 0.0 });
                }
            }
        }
    }

    fn tick_status(&mut self) {
        // battery
        let mut bat = String::from("—");
        if let Ok(rd) = fs::read_dir("/sys/class/power_supply") {
            for e in rd.flatten() {
                let p = e.path();
                if let Ok(cap) = fs::read_to_string(p.join("capacity")) {
                    if let Ok(n) = cap.trim().parse::<u32>() {
                        bat = format!("{}%", n);
                        break;
                    }
                }
            }
        }
        self.battery_lbl.set_text(&bat);

        // network
        let mut net = String::from("Network");
        let mut has_wifi = false;
        let mut has_eth = false;
        if let Ok(rd) = fs::read_dir("/sys/class/net") {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name == "lo" {
                    continue;
                }
                if e.path().join("wireless").exists() {
                    has_wifi = true;
                } else {
                    has_eth = true;
                }
            }
        }
        if has_wifi {
            net = "Wi-Fi".to_string();
        } else if has_eth {
            net = "Ethernet".to_string();
        } else {
            net = "No network".to_string();
        }
        self.network_lbl.set_text(&net);

        // volume
        let mut vol = String::from("Sound");
        if let Ok(out) = Command::new("pactl")
            .args(["get-sink-volume", "@DEFAULT_SINK@"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout);
            if let Some(pos) = s.find('%') {
                let digits: String = s[..pos]
                    .chars()
                    .rev()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                if !digits.is_empty() {
                    vol = format!("{}%", digits);
                }
            }
        }
        self.volume_lbl.set_text(&vol);
    }
}

// ------------------------- UI construction -------------------------

fn build_island() -> GtkBox {
    let b = GtkBox::new(Orientation::Horizontal, 6);
    b.add_css_class("island");
    b.set_valign(Align::Center);
    b
}

fn main() {
    adw::init().ok();
    let app = Application::builder()
        .application_id("org.volgaos.SuraShell")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        let initial_accent = { let a = read_config("accent"); if a.is_empty() { "#5882FA".to_string() } else { a } };
        provider.load_from_data(&css_for(&initial_accent));
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        let x11 = X11::new();
        let (sw, sh) = match &x11 {
            Some(x) => (x.screen_w as i32, x.screen_h as i32),
            None => (1280, 800),
        };

        // ---------- Desktop wallpaper window ----------
        let wallpaper = {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".to_string());
            let cfg = format!("{}/.config/sura/wallpaper", home);
            if let Ok(p) = fs::read_to_string(&cfg) {
                let p = p.trim();
                if !p.is_empty() && Path::new(p).exists() {
                    p.to_string()
                } else {
                    "/usr/share/backgrounds/volga/dark-01.png".to_string()
                }
            } else {
                "/usr/share/backgrounds/volga/dark-01.png".to_string()
            }
        };
        let desktop = Window::builder()
            .application(app)
            .title("sura-desktop")
            .decorated(false)
            .resizable(false)
            .default_width(sw)
            .default_height(sh)
            .build();
        desktop.add_css_class("sura-desktopwin");
        let overlay = Overlay::new();
        let picture = Picture::for_filename(&wallpaper);
        picture.set_content_fit(ContentFit::Cover);
        picture.set_can_shrink(true);
        picture.set_can_target(false);
        picture.set_hexpand(true);
        picture.set_vexpand(true);
        overlay.set_child(Some(&picture));

        // Desktop icons live in a GtkFixed layer so they can be dragged freely.
        let fixed = gtk4::Fixed::new();
        fixed.set_hexpand(true);
        fixed.set_vexpand(true);
        fixed.set_can_target(true);
        overlay.add_overlay(&fixed);
        desktop.set_child(Some(&overlay));

        let rubber = DrawingArea::new();
        rubber.set_size_request(0, 0);
        rubber.set_can_target(false);
        rubber.set_opacity(0.0);
        {
            let da = rubber.clone();
            rubber.set_draw_func(move |_area, cr, w, h| {
                if w <= 0 || h <= 0 { return; }
                cr.set_source_rgba(0.22, 0.60, 0.93, 0.25);
                cr.rectangle(0.0, 0.0, w as f64, h as f64);
                let _ = cr.fill();
                cr.set_source_rgba(0.38, 0.73, 1.0, 0.95);
                cr.set_line_width(1.5);
                cr.rectangle(0.75, 0.75, (w as f64) - 1.5, (h as f64) - 1.5);
                let _ = cr.stroke();
                let _ = da;
            });
        }
        fixed.put(&rubber, 0.0, 0.0);
        let desk = Rc::new(DeskState {
            fixed: fixed.clone(),
            icons: RefCell::new(Vec::new()),
            positions: RefCell::new(HashMap::new()),
            selected: RefCell::new(HashSet::new()),
            screen_w: sw,
            screen_h: sh,
            rubber: rubber.clone(),
            current_ctx_icon: RefCell::new(None),
            icon_menu_box: RefCell::new(None),
            ctx_open: RefCell::new(None),
            ctx_props: RefCell::new(None),
            ctx_rename: RefCell::new(None),
            ctx_delete: RefCell::new(None),
        });
        // desk_refresh deferred until icon_menu is created (see below)

        // Right-click context menu on the empty desktop area.
        let desktop_menu = Popover::new();
        desktop_menu.add_css_class("desktop-menu");
        desktop_menu.set_parent(&fixed);
        desktop_menu.set_has_arrow(false);
        let menu_box = GtkBox::new(Orientation::Vertical, 2);
        {
            let b = Button::with_label("Open VTerminal");
            let m = desktop_menu.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                spawn_bin("vterminal");
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("Create folder");
            let m = desktop_menu.clone();
            let d = desk.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                let _ = desk_create_folder();
                desk_refresh(&d);
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("Arrange icons");
            let m = desktop_menu.clone();
            let d = desk.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                desk_arrange(&d);
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("Align icons to grid");
            let m = desktop_menu.clone();
            let d = desk.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                desk_arrange(&d);
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("Refresh desktop");
            let m = desktop_menu.clone();
            let d = desk.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                desk_refresh(&d);
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("Create text file");
            let m = desktop_menu.clone();
            let d = desk.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                let dir = desktop_dir_path();
                let _ = fs::create_dir_all(&dir);
                for n in 1..1000 {
                    let name = if n == 1 { "New text file.txt".to_string() } else { format!("New text file {}.txt", n) };
                    let p = dir.join(&name);
                    if !p.exists() {
                        let _ = fs::write(&p, "");
                        break;
                    }
                }
                desk_refresh(&d);
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("Open terminal here");
            let m = desktop_menu.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".to_string());
                let desktop = format!("{}/Desktop", home);
                let _ = fs::create_dir_all(&desktop);
                spawn_detached(&format!("cd '{}' && vterminal", desktop));
            });
            menu_box.append(&b);
        }
        menu_box.append(&gtk4::Separator::new(Orientation::Horizontal));
        {
            let b = Button::with_label("Desktop settings / Wallpaper");
            let m = desktop_menu.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                if Path::new("/usr/bin/volga-settings").exists() {
                    spawn_detached("/usr/bin/volga-settings --page appearance");
                } else {
                    spawn_detached("volga-settings --page appearance");
                }
            });
            menu_box.append(&b);
        }
        {
            let b = Button::with_label("System settings");
            let m = desktop_menu.clone();
            b.connect_clicked(move |_| {
                m.popdown();
                spawn_bin("volga-settings");
            });
            menu_box.append(&b);
        }
        desktop_menu.set_child(Some(&menu_box));

        // Icon/folder context menu (right-click on a desktop icon) — GtkBox inside GtkFixed (no Popover).
        let icon_menu_box = GtkBox::new(Orientation::Vertical, 2);
        icon_menu_box.add_css_class("desktop-menu");
        icon_menu_box.set_visible(false);
        let open_btn = Button::with_label("Open");
        let props_btn = Button::with_label("About shortcut / Properties");
        let rename_btn = Button::with_label("Rename");
        let delete_btn = Button::with_label("Delete shortcut");
        icon_menu_box.append(&open_btn);
        icon_menu_box.append(&props_btn);
        icon_menu_box.append(&rename_btn);
        icon_menu_box.append(&gtk4::Separator::new(Orientation::Horizontal));
        icon_menu_box.append(&delete_btn);
        *desk.icon_menu_box.borrow_mut() = Some(icon_menu_box.clone());
        *desk.ctx_open.borrow_mut() = Some(open_btn.clone());
        *desk.ctx_props.borrow_mut() = Some(props_btn.clone());
        *desk.ctx_rename.borrow_mut() = Some(rename_btn.clone());
        *desk.ctx_delete.borrow_mut() = Some(delete_btn.clone());

        // Now that icon_menu exists, populate desktop icons.
        desk_refresh(&desk);

        // Open handler
        {
            let d = desk.clone();
            open_btn.connect_clicked(move |_| {
                desk_hide_icon_menu(&d);
                if let Some(id) = d.current_ctx_icon.borrow().clone() {
                    // find icon in load_desk_icons
                    if let Some(ic) = load_desk_icons().into_iter().find(|i| i.id == id) {
                        desk_launch(&ic);
                    }
                }
            });
        }
        // Properties handler
        {
            let d = desk.clone();
            props_btn.connect_clicked(move |_| {
                desk_hide_icon_menu(&d);
                if let Some(id) = d.current_ctx_icon.borrow().clone() {
                    let info = if id.starts_with("file:") {
                        let name = id.trim_start_matches("file:");
                        let p = desktop_dir_path().join(name);
                        let files = if p.is_dir() {
                            fs::read_dir(&p).map(|rd| rd.count()).unwrap_or(0)
                        } else { 0 };
                        let size = if p.is_file() { fs::metadata(&p).map(|m| m.len()).unwrap_or(0) } else { 0 };
                        format!("Path: {}\nFiles: {}\nSize: {} bytes", p.display(), files, size)
                    } else {
                        // built-in app
                        load_desk_icons().into_iter().find(|i| i.id == id)
                            .map(|ic| format!("Name: {}\nPath: {}\nCommand: {}", ic.label, ic.icon, ic.target))
                            .unwrap_or_default()
                    };
                    // show in a simple dialog via spawn? Just print to /tmp
                    let _ = fs::write("/tmp/sura-icon-props", info);
                }
            });
        }
        // Rename handler
        {
            let d = desk.clone();
            rename_btn.connect_clicked(move |_| {
                desk_hide_icon_menu(&d);
                if let Some(id) = d.current_ctx_icon.borrow().clone() {
                    if id.starts_with("file:") {
                        let name = id.trim_start_matches("file:").to_string();
                        let new_name = format!("{} (copy)", name);
                        let dir = desktop_dir_path();
                        let _ = fs::rename(dir.join(&name), dir.join(&new_name));
                        desk_refresh(&d);
                    }
                }
            });
        }
        // Delete handler (with confirmation via file removal)
        {
            let d = desk.clone();
            delete_btn.connect_clicked(move |_| {
                desk_hide_icon_menu(&d);
                if let Some(id) = d.current_ctx_icon.borrow().clone() {
                    if id.starts_with("file:") {
                        let name = id.trim_start_matches("file:");
                        let p = desktop_dir_path().join(name);
                        if p.is_dir() {
                            let _ = fs::remove_dir_all(&p);
                        } else {
                            let _ = fs::remove_file(&p);
                        }
                        desk_refresh(&d);
                    }
                }
            });
        }


        {
            let m = desktop_menu.clone();
            let fixed_c = fixed.clone();
            let d = desk.clone();
            let g = gtk4::GestureClick::new();
            g.set_button(3);
            g.connect_pressed(move |_, _, x, y| {
                desk_hide_icon_menu(&d);
                fixed_c.realize();
                m.set_parent(&fixed_c);
                let rect = gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1);
                m.set_pointing_to(Some(&rect));
                m.popup();
            });
            fixed.add_controller(g);
        }
        {
            let d = desk.clone();
            let g = gtk4::GestureClick::new();
            g.set_button(1);
            g.connect_pressed(move |gesture, _, x, y| {
                desk_hide_icon_menu(&d);
                for (_, b) in d.icons.borrow().iter() {
                    let alloc = b.allocation();
                    if x >= alloc.x() as f64 && x <= (alloc.x() + alloc.width()) as f64
                        && y >= alloc.y() as f64 && y <= (alloc.y() + alloc.height()) as f64 {
                        gesture.set_state(gtk4::EventSequenceState::Denied);
                        return;
                    }
                }
                desk_clear_selection(&d);
            });
            fixed.add_controller(g);
        }
        // Rubberband (lasso) selection on empty desktop.
        {
            let d = desk.clone();
            let g = gtk4::GestureDrag::new();
            g.set_button(1);
            let start: Rc<RefCell<Option<(f64,f64)>>> = Rc::new(RefCell::new(None));
            {
                let d = d.clone();
                let start = start.clone();
                g.connect_drag_begin(move |gesture, x, y| {
                    desk_hide_icon_menu(&d);
                    // If press is on an icon, let icon handle it.
                    for (_, b) in d.icons.borrow().iter() {
                        let alloc = b.allocation();
                        // allocation is relative to fixed? GtkFixed children allocations are in fixed coords.
                        if x >= alloc.x() as f64 && x <= (alloc.x() + alloc.width()) as f64
                            && y >= alloc.y() as f64 && y <= (alloc.y() + alloc.height()) as f64 {
                            let _ = gesture.set_state(gtk4::EventSequenceState::Denied);
                            return;
                        }
                    }
                    *start.borrow_mut() = Some((x, y));
                    desk_clear_selection(&d);
                    d.rubber.set_visible(true);
                    d.rubber.set_opacity(1.0);
                    d.rubber.set_size_request(1, 1);
                    d.fixed.move_(&d.rubber, x, y);
                    d.rubber.queue_draw();
                });
            }
            {
                let d = d.clone();
                let start = start.clone();
                g.connect_drag_update(move |_, ox, oy| {
                    let Some((sx, sy)) = *start.borrow() else { return };
                    let x = sx.min(sx + ox);
                    let y = sy.min(sy + oy);
                    let w = (ox).abs().max(1.0);
                    let h = (oy).abs().max(1.0);
                    d.fixed.move_(&d.rubber, x, y);
                    d.rubber.set_size_request(w as i32, h as i32);
                    d.rubber.queue_draw();
                    // select icons intersecting
                    let x1 = x; let y1 = y; let x2 = x + w; let y2 = y + h;
                    desk_select_rect(&d, x1, y1, x2, y2);
                });
            }
            {
                let d = d.clone();
                let start = start.clone();
                g.connect_drag_end(move |_, _, _| {
                    *start.borrow_mut() = None;
                    d.rubber.set_visible(false);
                    d.rubber.set_opacity(0.0);
                    d.rubber.set_size_request(0, 0);
                });
            }
            fixed.add_controller(g);
        }

        // ---------- Top panel window (3 floating islands) ----------
        let panel = Window::builder()
            .application(app)
            .title("sura-panel")
            .decorated(false)
            .resizable(false)
            .default_width(sw)
            .default_height(64)
            .build();
        panel.add_css_class("sura-panel");
        let center = CenterBox::new();
        center.set_margin_start(14);
        center.set_margin_end(14);
        center.set_margin_top(8);
        center.set_margin_bottom(4);

        // Left island: VolgaOS / Sura UI + 4 workspaces + active title
        let left = build_island();
        let brand_btn = Button::new();
        brand_btn.add_css_class("brand-button");
        let brand_box = GtkBox::new(Orientation::Horizontal, 6);
        let brand_icon = icon_widget("/usr/share/icons/hicolor/scalable/apps/volga-os.svg", 20);
        brand_box.append(&brand_icon);
        let brand_lbl = Label::new(Some("VolgaOS · Sura UI"));
        brand_box.append(&brand_lbl);
        brand_btn.set_child(Some(&brand_box));
        left.append(&brand_btn);

        let mut ws_btns = Vec::new();
        for i in 1..=4u32 {
            let b = Button::with_label(&i.to_string());
            b.add_css_class("workspace-btn");
            b.set_tooltip_text(Some(&format!("Workspace {}", i)));
            left.append(&b);
            ws_btns.push(b);
        }
        let title_lbl = Label::new(Some("Sura UI"));
        title_lbl.add_css_class("title-label");
        title_lbl.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        title_lbl.set_max_width_chars(38);
        left.append(&title_lbl);
        center.set_start_widget(Some(&left));

        // Center island: clock & date
        let mid = build_island();
        let clock_box = GtkBox::new(Orientation::Vertical, 0);
        clock_box.set_margin_start(8);
        clock_box.set_margin_end(8);
        let time_lbl = Label::new(Some("--:--"));
        time_lbl.add_css_class("clock-time");
        let date_lbl = Label::new(Some("--.--.----"));
        date_lbl.add_css_class("clock-date");
        clock_box.append(&time_lbl);
        clock_box.append(&date_lbl);
        mid.append(&clock_box);
        center.set_center_widget(Some(&mid));

        // Right island: layout, network, volume, battery, power
        let right = build_island();
        let layout_btn = Button::with_label("RU");
        layout_btn.add_css_class("status-btn");
        layout_btn.set_tooltip_text(Some("Keyboard layout"));
        layout_btn.connect_clicked(|b| {
            let cur = b.label().map(|s| s.to_string()).unwrap_or_default();
            let next = if cur.trim() == "RU" { "EN" } else { "RU" };
            let layout = if next == "RU" { "ru" } else { "us" };
            spawn_detached(&format!("setxkbmap -layout {}", layout));
            b.set_label(next);
        });
        right.append(&layout_btn);

        let net_btn = Button::new();
        net_btn.add_css_class("status-btn");
        let net_box = GtkBox::new(Orientation::Horizontal, 4);
        let net_icon = Image::from_icon_name("network-wireless-symbolic");
        net_icon.set_pixel_size(16);
        let network_lbl = Label::new(Some("Network"));
        net_box.append(&net_icon);
        net_box.append(&network_lbl);
        net_btn.set_child(Some(&net_box));
        net_btn.connect_clicked(|_| spawn_detached("/usr/bin/volga-settings"));
        right.append(&net_btn);

        let vol_btn = Button::new();
        vol_btn.add_css_class("status-btn");
        let vol_box = GtkBox::new(Orientation::Horizontal, 4);
        let vol_icon = Image::from_icon_name("audio-volume-high-symbolic");
        vol_icon.set_pixel_size(16);
        let volume_lbl = Label::new(Some("Sound"));
        vol_box.append(&vol_icon);
        vol_box.append(&volume_lbl);
        vol_btn.set_child(Some(&vol_box));
        vol_btn.connect_clicked(|_| spawn_detached("/usr/bin/volga-settings"));
        right.append(&vol_btn);

        let bat_btn = Button::new();
        bat_btn.add_css_class("status-btn");
        let bat_box = GtkBox::new(Orientation::Horizontal, 4);
        let bat_icon = Image::from_icon_name("battery-symbolic");
        bat_icon.set_pixel_size(16);
        let battery_lbl = Label::new(Some("—"));
        bat_box.append(&bat_icon);
        bat_box.append(&battery_lbl);
        bat_btn.set_child(Some(&bat_box));
        bat_btn.connect_clicked(|_| spawn_detached("/usr/bin/volga-settings"));
        right.append(&bat_btn);

        let power_menu = gtk4::MenuButton::new();
        power_menu.set_icon_name("system-shutdown-symbolic");
        power_menu.set_always_show_arrow(false);
        power_menu.add_css_class("power-btn");
        power_menu.set_tooltip_text(Some("Power menu"));
        let popover = Popover::new();
        let pop_box = GtkBox::new(Orientation::Vertical, 2);
        pop_box.set_margin_top(8);
        pop_box.set_margin_bottom(8);
        pop_box.set_margin_start(8);
        pop_box.set_margin_end(8);
        for (label, cmd) in [
            ("Reboot", "systemctl reboot"),
            ("Shut down", "systemctl poweroff"),
            ("Log out", "pkill -TERM -f /usr/bin/sura-session || pkill -TERM -x sura-session"),
        ] {
            let b = Button::with_label(label);
            let pop_c = popover.clone();
            b.connect_clicked(move |_| {
                pop_c.popdown();
                spawn_detached(cmd);
            });
            pop_box.append(&b);
        }
        popover.set_child(Some(&pop_box));
        power_menu.set_popover(Some(&popover));
        right.append(&power_menu);
        center.set_end_widget(Some(&right));

        panel.set_child(Some(&center));

        // ---------- Bottom floating dock ----------
        let dock_win = Window::builder()
            .application(app)
            .title("sura-dock")
            .decorated(false)
            .resizable(false)
            .default_width(sw)
            .default_height(108)
            .build();
        dock_win.add_css_class("sura-dockwin");
        let dock_box = GtkBox::new(Orientation::Horizontal, 4);
        dock_box.add_css_class("dock");
        dock_box.set_halign(Align::Center);
        dock_box.set_valign(Align::End);
        dock_box.set_margin_bottom(10);
        let mut dock_indicators = Vec::new();
        for app_def in DOCK_APPS.iter() {
            let btn = Button::new();
            btn.add_css_class("dock-item");
            btn.set_tooltip_text(Some(app_def.label));
            let col = GtkBox::new(Orientation::Vertical, 2);
            let icon = icon_widget(app_def.icon, 38);
            icon.set_halign(Align::Center);
            col.append(&icon);
            let ind = GtkBox::new(Orientation::Horizontal, 0);
            ind.add_css_class("dock-indicator");
            ind.set_halign(Align::Center);
            ind.set_size_request(20, 4);
            ind.set_opacity(0.0);
            col.append(&ind);
            btn.set_child(Some(&col));
            let bin = app_def.bin.to_string();
            let aliases: Vec<&'static str> = app_def.aliases.to_vec();
            btn.connect_clicked(move |_| {
                if let Some(x) = X11::new() {
                    if let Some(w) = x.find_window(&aliases) {
                        x.activate_window(w);
                        return;
                    }
                }
                spawn_bin(&bin);
            });
            dock_box.append(&btn);
            dock_indicators.push(ind);
        }
        dock_win.set_child(Some(&dock_box));

        // ---------- Launcher window ----------
        let launcher = Window::builder()
            .application(app)
            .title("Sura Launcher")
            .decorated(false)
            .resizable(false)
            .default_width(760)
            .default_height(560)
            .build();
        launcher.add_css_class("launcher-window");
        let lroot = GtkBox::new(Orientation::Vertical, 10);
        lroot.set_margin_top(16);
        lroot.set_margin_bottom(16);
        lroot.set_margin_start(16);
        lroot.set_margin_end(16);
        let ltitle = Label::new(Some("Applications"));
        ltitle.add_css_class("launcher-title");
        ltitle.set_halign(Align::Start);
        lroot.append(&ltitle);
        // Category chips
        let cats_row = GtkBox::new(Orientation::Horizontal, 6);
        let mut cat_btns: Vec<(String, Button)> = Vec::new();
        for (key, label) in [("all", "All"), ("system", "System"), ("internet", "Internet"), ("games", "Games"), ("media", "Media")] {
            let b = Button::with_label(label);
            b.add_css_class("launcher-cat");
            if key == "all" { b.add_css_class("active"); }
            cats_row.append(&b);
            cat_btns.push((key.to_string(), b));
        }
        lroot.append(&cats_row);
        let search = SearchEntry::new();
        search.add_css_class("sura-search");
        search.set_placeholder_text(Some("Search applications... or calculator: = 256 * 16"));
        lroot.append(&search);
        let calc_lbl = Label::new(Some(""));
        calc_lbl.add_css_class("calc-result");
        calc_lbl.set_halign(Align::Fill);
        calc_lbl.set_xalign(0.0);
        calc_lbl.set_visible(false);
        lroot.append(&calc_lbl);
        let scroll = ScrolledWindow::new();
        scroll.set_vexpand(true);
        scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
        let list = ListBox::new();
        list.add_css_class("launcher-list");
        list.set_selection_mode(gtk4::SelectionMode::Single);
        list.set_activate_on_single_click(true);
        scroll.set_child(Some(&list));
        lroot.append(&scroll);
        launcher.set_child(Some(&lroot));

        let shell = Rc::new(RefCell::new(Shell {
            x11,
            _desktop: desktop.clone(),
            _panel: panel.clone(),
            _dock: dock_win.clone(),
            launcher: launcher.clone(),
            desktop_picture: picture.clone(),
            css_provider: provider.clone(),
            search: search.clone(),
            calc_lbl: calc_lbl.clone(),
            list: list.clone(),
            apps: Vec::new(),
            cat: "all".to_string(),
            query: String::new(),
            calc_result: None,
            launcher_xid: None,
            btn_was_down: false,
            current_wallpaper: wallpaper.clone(),
            current_accent: initial_accent.clone(),
            time_lbl: time_lbl.clone(),
            date_lbl: date_lbl.clone(),
            title_lbl: title_lbl.clone(),
            ws_btns: ws_btns.clone(),
            cat_btns: cat_btns.clone(),
            dock_indicators,
            battery_lbl: battery_lbl.clone(),
            network_lbl: network_lbl.clone(),
            volume_lbl: volume_lbl.clone(),
            layout_btn: layout_btn.clone(),
        }));

        // Workspace buttons use the shell's long-lived X11 connection so the
        // ClientMessage is always flushed and delivered before anything closes.
        for (i, b) in ws_btns.iter().enumerate() {
            let s = shell.clone();
            let idx = i as u32;
            b.connect_clicked(move |_| {
                if let Ok(st) = s.try_borrow() {
                    if let Some(x) = &st.x11 {
                        x.switch_desktop(idx);
                    }
                }
            });
        }

        // Category chips
        for (key, btn) in &cat_btns {
            let s = shell.clone();
            let key = key.clone();
            let btns = cat_btns.clone();
            btn.connect_clicked(move |_| {
                if let Ok(mut st) = s.try_borrow_mut() {
                    st.cat = key.clone();
                    for (k, b) in &btns {
                        if *k == key { b.add_css_class("active"); } else { b.remove_css_class("active"); }
                    }
                    for (k, b) in &st.cat_btns {
                        if *k == key { b.add_css_class("active"); } else { b.remove_css_class("active"); }
                    }
                    let q = st.query.clone();
                    st.filter_launcher(&q);
                }
            });
        }
        // Brand button -> toggle launcher
        {
            let s = shell.clone();
            brand_btn.connect_clicked(move |_| {
                if let Ok(mut st) = s.try_borrow_mut() {
                    st.toggle_launcher();
                }
            });
        }
        // Search filter
        {
            let st = shell.clone();
            search.connect_search_changed(move |entry| {
                if let Ok(mut s) = st.try_borrow_mut() {
                    s.filter_launcher(&entry.text());
                }
            });
        }
        // Launch on row activation
        {
            let s = shell.clone();
            list.connect_row_activated(move |_, row| {
                let idx = row.index();
                if idx >= 0 {
                    if let Ok(mut st) = s.try_borrow_mut() {
                        st.launch_index(idx as usize);
                    }
                }
            });
        }
        // Enter in the search field launches the first visible match
        {
            let s = shell.clone();
            let list_c = list.clone();
            search.connect_activate(move |_| {
                // Calculator result takes priority: Enter copies it to the clipboard.
                let calc = s.try_borrow().ok().and_then(|st| st.calc_result.clone());
                if let Some(res) = calc {
                    if let Some(display) = gtk4::gdk::Display::default() {
                        display.clipboard().set_text(&res);
                    }
                    if let Ok(st) = s.try_borrow() {
                        st.calc_lbl.set_text(&format!("= {}   ·   copied to clipboard", res));
                    }
                    return;
                }
                let mut child = list_c.first_child();
                while let Some(w) = child {
                    if let Some(row) = w.downcast_ref::<ListBoxRow>() {
                        if row.is_visible() {
                            let idx = row.index();
                            if idx >= 0 {
                                if let Ok(mut st) = s.try_borrow_mut() {
                                    st.launch_index(idx as usize);
                                }
                            }
                            break;
                        }
                    }
                    child = w.next_sibling();
                }
            });
        }
        // Escape closes launcher; close request hides instead of quitting shell
        {
            let w = launcher.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(gtk4::PropagationPhase::Capture);
            key.connect_key_pressed(move |_, k, _, _| {
                if k == Key::Escape {
                    w.hide();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            launcher.add_controller(key);
            {
                let s2 = shell.clone();
                let g = gtk4::GestureClick::new();
                g.connect_pressed(move |_, _, _, _| {
                    if let Ok(st) = s2.try_borrow() {
                        if st.launcher.is_visible() {
                            st.launcher.hide();
                            st.calc_lbl.set_visible(false);
                        }
                    }
                });
                desktop.add_controller(g);
            }
            launcher.connect_close_request(|w| {
                w.hide();
                glib::Propagation::Stop
            });
        }

        // Present windows: desktop first, then panel/dock, launcher hidden
        desktop.present();
        panel.present();
        dock_win.present();

        // Set EWMH window types (dock / desktop) after X11 windows exist.
        glib::timeout_add_local_once(Duration::from_millis(350), move || {
            if let Ok((conn2, screen_num2)) = RustConnection::connect(None) {
                if let Some(scr2) = conn2.setup().roots.get(screen_num2) {
                    let root2 = scr2.root;
                    for (title, tname) in [
                        ("sura-desktop", "_NET_WM_WINDOW_TYPE_DESKTOP"),
                        ("sura-panel", "_NET_WM_WINDOW_TYPE_DOCK"),
                        ("sura-dock", "_NET_WM_WINDOW_TYPE_DOCK"),
                        ("Sura Launcher", "_NET_WM_WINDOW_TYPE_POPUP_MENU"),
                    ] {
                        if let Some(w) = find_shell_window(&conn2, root2, title) {
                            let ta = conn2
                                .intern_atom(false, b"_NET_WM_WINDOW_TYPE")
                                .ok()
                                .and_then(|c| c.reply().ok())
                                .map(|r| r.atom);
                            let sa = conn2
                                .intern_atom(false, tname.as_bytes())
                                .ok()
                                .and_then(|c| c.reply().ok())
                                .map(|r| r.atom);
                            if let (Some(t), Some(s)) = (ta, sa) {
                                let _ = conn2.change_property32(
                                    PropMode::REPLACE,
                                    w,
                                    t,
                                    AtomEnum::ATOM,
                                    &[s],
                                );
                                let _ = conn2.flush();
                            }
                        }
                    }
                }
            }
        });

        // initial values
        if let Ok(mut st) = shell.try_borrow_mut() {
            st.tick_clock();
            st.filter_launcher("");
        }
        {
            let s = shell.clone();
            glib::timeout_add_local(Duration::from_millis(160), move || {
                if let Ok(st) = s.try_borrow() {
                    st.tick_quick();
                }
                glib::ControlFlow::Continue
            });
        }
        {
            let s = shell.clone();
            glib::timeout_add_seconds_local(1, move || {
                if let Ok(mut st) = s.try_borrow_mut() {
                    st.tick_clock();
                    st.tick_status();
                    st.tick_config();
                }
                glib::ControlFlow::Continue
            });
        }
        {
            let s = shell.clone();
            glib::timeout_add_local(Duration::from_millis(60), move || {
                let toggle = Path::new("/tmp/sura-shell-toggle");
                if toggle.exists() {
                    let _ = fs::remove_file(toggle);
                    if let Ok(mut st) = s.try_borrow_mut() {
                        st.toggle_launcher();
                    }
                }
                let refresh = Path::new("/tmp/sura-shell-refresh-launcher");
                if refresh.exists() {
                    let _ = fs::remove_file(refresh);
                    if let Ok(mut st) = s.try_borrow_mut() {
                        if !st.apps.is_empty() {
                            st.refresh_launcher();
                            let q = st.query.clone();
                            st.filter_launcher(&q);
                        }
                    }
                }
                // Close the launcher when clicking outside of it.
                let mut hide = false;
                if let Ok(mut st) = s.try_borrow_mut() {
                    if st.launcher.is_visible() {
                        if st.launcher_xid.is_none() {
                            st.launcher_xid = st.x11.as_ref().and_then(|x| x.find_window_by_title("Sura Launcher"));
                        }
                        let info = st.x11.as_ref().and_then(|x| {
                            let ptr = x.pointer_info()?;
                            let rect = st.launcher_xid.and_then(|w| x.window_rect(w))?;
                            Some((ptr.0, ptr.1, ptr.3, rect))
                        });
                        if let Some((rx, ry, mask, (lx, ly, lw, lh))) = info {
                            let down = (mask & 0x100) != 0; // Button1Mask
                            if down && !st.btn_was_down {
                                let inside = rx >= lx && rx < lx + lw as i16 && ry >= ly && ry < ly + lh as i16;
                                if !inside { hide = true; }
                            }
                            st.btn_was_down = down;
                        }
                    } else {
                        st.btn_was_down = false;
                        st.launcher_xid = None;
                    }
                }
                if hide {
                    if let Ok(st) = s.try_borrow() {
                        st.launcher.hide();
                        st.calc_lbl.set_visible(false);
                    }
                }
                glib::ControlFlow::Continue
            });
        }

        // Keep the app alive even when launcher is hidden.
        let _ = app;
    });

    // Run and ignore return value
    let _ = app.run();
}

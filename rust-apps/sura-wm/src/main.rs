// Sura WM — lightweight reparenting X11 window manager for VolgaOS / Sura UI
use std::collections::{HashMap, HashSet, VecDeque};
use std::process::Command;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT, CURRENT_TIME, NONE};
use cairo::{Context as CairoContext, Format as CairoFormat, ImageSurface};
use pango::FontDescription;
use pangocairo::functions::{create_layout, show_layout};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

const TITLE_H: u16 = 28;
const BTN_W: f64 = 30.0;
const DESKTOPS: u32 = 4;
// Sura Orbit draws floating HUD wings and a bottom capsule over the desktop;
// windows own the full screen work area.
const TOP_BAR: u16 = 0;
const DOCK_H: u16 = 0;

const C_BG: u32 = 0x181A1F;
const C_ACCENT: u32 = 0x9CA3AF;
const C_BORDER: u32 = 0x262A34;
const C_TITLE_ACTIVE: u32 = 0x14171D;
const C_TITLE_INACTIVE: u32 = 0x14171D;
const C_TEXT_ACTIVE: u32 = 0xF8FAFC;
const C_TEXT_INACTIVE: u32 = 0x9CA3AF;

// X11 keysyms
const XK_TAB: u32 = 0xff09;
const XK_RETURN: u32 = 0xff0d;
const XK_F4: u32 = 0xffc1;
const XK_LEFT: u32 = 0xff51;
const XK_UP: u32 = 0xff52;
const XK_RIGHT: u32 = 0xff53;
const XK_DOWN: u32 = 0xff54;
const XK_SUPER_L: u32 = 0xffeb;
const XK_SUPER_R: u32 = 0xffec;
const XK_1: u32 = 0x31;
const XK_2: u32 = 0x32;
const XK_3: u32 = 0x33;
const XK_4: u32 = 0x34;
const XK_Q: u32 = 0x71;
const XK_E: u32 = 0x65;
const XK_T: u32 = 0x74;
const XK_V: u32 = 0x76;
const XK_L: u32 = 0x6c;
const XK_K: u32 = 0x6b;
const XK_S: u32 = 0x73;
const XK_PRINT: u32 = 0xff61;
const XK_DELETE: u32 = 0xffff;
// XF86 media/brightness keysyms
const XF86_AUDIO_RAISE: u32 = 0x1008ff13;
const XF86_AUDIO_LOWER: u32 = 0x1008ff11;
const XF86_AUDIO_MUTE: u32 = 0x1008ff12;
const XF86_AUDIO_PLAY: u32 = 0x1008ff14;
const XF86_MON_BRIGHTNESS_UP: u32 = 0x1008ff02;
const XF86_MON_BRIGHTNESS_DOWN: u32 = 0x1008ff03;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dir {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

#[derive(Clone)]
struct Win {
    client: Window,
    frame: Window,
    titlebar: Window,
    grips: Vec<(Window, Dir)>,
    title: String,
    wm_class: String,
    desktop: u32,
    minimized: bool,
    maximized: bool,
    hover: u8,
    saved: Option<(i16, i16, u16, u16)>,
}

#[derive(Clone, Copy)]
struct Drag {
    client: Window,
    off_x: i16,
    off_y: i16,
}

#[derive(Clone, Copy)]
struct Resize {
    client: Window,
    dir: Dir,
    start_x: i16,
    start_y: i16,
    fx: i16,
    fy: i16,
    fw: u16,
    fh: u16,
}

struct Atoms {
    wm_protocols: Atom,
    wm_delete: Atom,
    wm_change_state: Atom,
    net_supported: Atom,
    net_client_list: Atom,
    net_active_window: Atom,
    net_number_of_desktops: Atom,
    net_current_desktop: Atom,
    net_wm_desktop: Atom,
    net_wm_state: Atom,
    net_wm_state_max_h: Atom,
    net_wm_state_max_v: Atom,
    net_wm_state_hidden: Atom,
    net_wm_state_above: Atom,
    net_wm_window_type: Atom,
    net_wm_window_type_dock: Atom,
    net_wm_window_type_desktop: Atom,
    net_wm_window_type_normal: Atom,
    motif_wm_hints: Atom,
    net_wm_name: Atom,
    utf8_string: Atom,
    net_close_window: Atom,
    net_supporting_wm_check: Atom,
    net_wm_strut: Atom,
    net_workarea: Atom,
}

impl Atoms {
    fn new(conn: &RustConnection) -> Res<Self> {
        let mut intern = |name: &[u8]| -> Res<Atom> {
            Ok(conn.intern_atom(false, name)?.reply()?.atom)
        };
        Ok(Self {
            wm_protocols: intern(b"WM_PROTOCOLS")?,
            wm_delete: intern(b"WM_DELETE_WINDOW")?,
            wm_change_state: intern(b"WM_CHANGE_STATE")?,
            net_supported: intern(b"_NET_SUPPORTED")?,
            net_client_list: intern(b"_NET_CLIENT_LIST")?,
            net_active_window: intern(b"_NET_ACTIVE_WINDOW")?,
            net_number_of_desktops: intern(b"_NET_NUMBER_OF_DESKTOPS")?,
            net_current_desktop: intern(b"_NET_CURRENT_DESKTOP")?,
            net_wm_desktop: intern(b"_NET_WM_DESKTOP")?,
            net_wm_state: intern(b"_NET_WM_STATE")?,
            net_wm_state_max_h: intern(b"_NET_WM_STATE_MAXIMIZED_HORZ")?,
            net_wm_state_max_v: intern(b"_NET_WM_STATE_MAXIMIZED_VERT")?,
            net_wm_state_hidden: intern(b"_NET_WM_STATE_HIDDEN")?,
            net_wm_state_above: intern(b"_NET_WM_STATE_ABOVE")?,
            net_wm_window_type: intern(b"_NET_WM_WINDOW_TYPE")?,
            net_wm_window_type_dock: intern(b"_NET_WM_WINDOW_TYPE_DOCK")?,
            net_wm_window_type_desktop: intern(b"_NET_WM_WINDOW_TYPE_DESKTOP")?,
            net_wm_window_type_normal: intern(b"_NET_WM_WINDOW_TYPE_NORMAL")?,
            motif_wm_hints: intern(b"_MOTIF_WM_HINTS")?,
            net_wm_name: intern(b"_NET_WM_NAME")?,
            utf8_string: intern(b"UTF8_STRING")?,
            net_close_window: intern(b"_NET_CLOSE_WINDOW")?,
            net_supporting_wm_check: intern(b"_NET_SUPPORTING_WM_CHECK")?,
            net_wm_strut: intern(b"_NET_WM_STRUT")?,
            net_workarea: intern(b"_NET_WORKAREA")?,
        })
    }
}

struct Wm {
    conn: RustConnection,
    root: Window,
    screen_w: u16,
    screen_h: u16,
    atoms: Atoms,
    gc: Gcontext,
    font: Font,
    windows: Vec<Win>,
    active: Option<Window>,
    current: u32,
    overlays: Vec<Window>,
    backgrounds: Vec<Window>,
    drag: Option<Drag>,
    resize: Option<Resize>,
    csd_saved: HashMap<Window, (i16, i16, u16, u16)>,
    shape_cache: HashMap<Window, (u16, u16)>,
    pending_events: VecDeque<Event>,
    csd_maximized: HashSet<Window>,
    csd_clients: Vec<Window>,
    last_click: Option<(Window, Instant)>,
    super_press: Option<Instant>,
    super_used: bool,
    keycodes: HashMap<u32, u8>,
}

fn chrono_like_timestamp() -> String {
    std::process::Command::new("date")
        .arg("+%Y-%m-%d_%H-%M-%S")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "screenshot".to_string())
}

fn rounded_rect(cr: &CairoContext, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

fn grip_rects(fw: u16, fh: u16) -> [(Dir, i16, i16, u16, u16); 8] {
    let edge = 6u16;
    let corner = 12u16;
    [
        (Dir::N, 0, 0, fw, edge),
        (Dir::S, 0, fh.saturating_sub(edge) as i16, fw, edge),
        (Dir::W, 0, 0, edge, fh),
        (Dir::E, fw.saturating_sub(edge) as i16, 0, edge, fh),
        (Dir::NW, 0, 0, corner, corner),
        (Dir::NE, fw.saturating_sub(corner) as i16, 0, corner, corner),
        (Dir::SW, 0, fh.saturating_sub(corner) as i16, corner, corner),
        (
            Dir::SE,
            fw.saturating_sub(corner) as i16,
            fh.saturating_sub(corner) as i16,
            corner,
            corner,
        ),
    ]
}

fn icon_name_for(wm_class: &str, title: &str) -> Option<String> {
    let cls = wm_class.trim().to_lowercase();
    let tl = title.trim().to_lowercase();
    let mut name: Option<String> = None;
    if cls.contains("vterminal") || tl.starts_with("vterminal") {
        name = Some("vterminal".to_string());
    } else if cls.contains("volga-settings") || cls.contains("volga_settings") || tl.starts_with("settings") {
        name = Some("volga-settings".to_string());
    } else if cls.contains("volga-files") || cls.contains("volga_files") || tl.starts_with("files") {
        name = Some("volga-files".to_string());
    } else if cls.contains("volga-monitor") || tl.starts_with("monitor") {
        name = Some("volga-monitor".to_string());
    } else if cls.contains("volga-notes") || tl.starts_with("notes") {
        name = Some("volga-notes".to_string());
    } else if cls.contains("volzhskiy") || tl.starts_with("volzhskiy") {
        name = Some("volzhskiy-ota".to_string());
    } else if cls.contains("calamares") || tl.contains("install volgaos") || tl.contains("install volga") {
        name = Some("volga-installer".to_string());
    } else if cls.contains("firefox") || tl.starts_with("firefox") {
        name = Some("firefox".to_string());
    }
    // Fall back to wm_class itself / first title word.
    if name.is_none() {
        if !cls.is_empty() {
            name = Some(cls.clone());
        } else if !tl.is_empty() {
            name = Some(tl.split_whitespace().next().unwrap_or("").to_string());
        }
    }
    name.filter(|n| !n.is_empty())
}

fn resolve_icon_path(wm_class: &str, title: &str) -> Option<String> {
    let name = icon_name_for(wm_class, title)?;
    let share = std::env::var("SURA_USR_SHARE").unwrap_or_else(|_| "/usr/share".to_string());
    let share = share.trim_end_matches('/');
    let mut roots = vec![share.to_string(), "/usr/share".to_string()];
    roots.dedup();
    for root in &roots {
        let p = format!("{}/icons/hicolor/scalable/apps/{}.svg", root, name);
        if std::path::Path::new(&p).exists() {
            return Some(p);
        }
        let p2 = format!("{}/icons/hicolor/scalable/apps/{}.png", root, name);
        if std::path::Path::new(&p2).exists() {
            return Some(p2);
        }
        // also try pixmaps
        let p3 = format!("{}/pixmaps/{}.svg", root, name);
        if std::path::Path::new(&p3).exists() {
            return Some(p3);
        }
    }
    None
}

fn load_icon_surface(path: &str) -> Option<cairo::ImageSurface> {
    if path.is_empty() || !std::path::Path::new(path).exists() {
        return None;
    }
    let pixbuf = if path.ends_with(".svg") || path.ends_with(".png") {
        gdk_pixbuf::Pixbuf::from_file_at_scale(path, 20, 20, true).ok()?
    } else {
        return None;
    };
    let png = pixbuf.save_to_bufferv("png", &[]).ok()?;
    let mut cursor = std::io::Cursor::new(png);
    cairo::ImageSurface::create_from_png(&mut cursor).ok()
}

fn ascii_title(title: &str, max_chars: usize) -> String {
    let mut s: String = title.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
    if s.trim().is_empty() {
        s = "VolgaOS".to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    if s.chars().count() > max_chars {
        if max_chars > 3 {
            let mut t: String = s.chars().take(max_chars - 3).collect();
            t.push_str("...");
            s = t;
        } else {
            s = s.chars().take(max_chars).collect();
        }
    }
    s
}

impl Wm {
    fn init(&mut self) -> Res<()> {
        // Become the window manager.
        self.conn.change_window_attributes(
            self.root,
            &ChangeWindowAttributesAux::new()
                .event_mask(EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY | EventMask::STRUCTURE_NOTIFY),
        )?.check()?;

        // EWMH root properties
        self.set_cardinal(self.root, self.atoms.net_number_of_desktops, DESKTOPS)?;
        self.set_cardinal(self.root, self.atoms.net_current_desktop, 0)?;
        // The Sura Orbit shell has no reserved panels: the whole screen is work area.
        self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_workarea,
            AtomEnum::CARDINAL,
            &[0, 0, self.screen_w as u32, self.screen_h as u32],
        )?;
        self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_client_list,
            AtomEnum::WINDOW,
            &[],
        )?;
        self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_active_window,
            AtomEnum::WINDOW,
            &[0],
        )?;
        let supported = [
            self.atoms.net_supported,
            self.atoms.net_client_list,
            self.atoms.net_active_window,
            self.atoms.net_number_of_desktops,
            self.atoms.net_current_desktop,
            self.atoms.net_wm_desktop,
            self.atoms.net_wm_state,
            self.atoms.net_wm_state_max_h,
            self.atoms.net_wm_state_max_v,
            self.atoms.net_wm_state_hidden,
            self.atoms.net_wm_window_type,
            self.atoms.net_wm_window_type_dock,
            self.atoms.net_wm_window_type_desktop,
            self.atoms.net_wm_window_type_normal,
            self.atoms.net_wm_name,
            self.atoms.net_close_window,
            self.atoms.net_wm_strut,
            self.atoms.net_workarea,
        ];
        self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_supported,
            AtomEnum::ATOM,
            &supported,
        )?;

        // _NET_SUPPORTING_WM_CHECK
        let support = self.conn.generate_id()?;
        self.conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            support,
            self.root,
            -10,
            -10,
            1,
            1,
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )?;
        self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_supporting_wm_check,
            AtomEnum::WINDOW,
            &[support],
        )?;
        self.conn.change_property32(
            PropMode::REPLACE,
            support,
            self.atoms.net_supporting_wm_check,
            AtomEnum::WINDOW,
            &[support],
        )?;
        self.conn.change_property8(
            PropMode::REPLACE,
            support,
            self.atoms.net_wm_name,
            self.atoms.utf8_string,
            b"Sura WM",
        )?;

        // Keyboard map
        let (min_kc, max_kc) = {
            let setup = self.conn.setup();
            (setup.min_keycode, setup.max_keycode)
        };
        let mapping = self
            .conn
            .get_keyboard_mapping(min_kc, max_kc - min_kc + 1)?
            .reply()?;
        let per = mapping.keysyms_per_keycode as usize;
        if per > 0 {
            for (i, chunk) in mapping.keysyms.chunks(per).enumerate() {
                let kc = min_kc + i as u8;
                for &sym in chunk {
                    if sym != 0 {
                        self.keycodes.entry(sym as u32).or_insert(kc);
                    }
                }
            }
        }

        // Window-manager shortcuts
        for sym in [XK_1, XK_2, XK_3, XK_4, XK_LEFT, XK_RIGHT, XK_UP, XK_Q, XK_RETURN] {
            if let Some(&kc) = self.keycodes.get(&sym) {
                let _ = self.conn.grab_key(
                    true,
                    self.root,
                    ModMask::M4,
                    kc,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                );
            }
        }
        for sym in [XK_TAB, XK_F4] {
            if let Some(&kc) = self.keycodes.get(&sym) {
                let _ = self.conn.grab_key(
                    true,
                    self.root,
                    ModMask::M1,
                    kc,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                );
            }
        }
        // Ctrl+Alt+Left/Right switches virtual desktops
        for sym in [XK_LEFT, XK_RIGHT] {
            if let Some(&kc) = self.keycodes.get(&sym) {
                let _ = self.conn.grab_key(
                    true,
                    self.root,
                    ModMask::M1 | ModMask::CONTROL,
                    kc,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                );
            }
        }
        for sym in [XK_SUPER_L, XK_SUPER_R] {
            if let Some(&kc) = self.keycodes.get(&sym) {
                let _ = self.conn.grab_key(
                    true,
                    self.root,
                    ModMask::from(0u16),
                    kc,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                );
            }
        }
        // Extra WM shortcuts (best-effort: only if keycodes exist).
        let grab = |conn: &RustConnection, root: Window, sym: u32, mods: ModMask, keycodes: &HashMap<u32,u8>| {
            if let Some(&kc) = keycodes.get(&sym) { let _ = conn.grab_key(true, root, mods, kc, GrabMode::ASYNC, GrabMode::ASYNC); }
        };
        // Super + arrows / Enter / E / Q / T / L / V / K / Tab / 1..4
        for sym in [XK_LEFT, XK_RIGHT, XK_UP, XK_DOWN] {
            grab(&self.conn, self.root, sym, ModMask::M4, &self.keycodes);
        }
        for sym in [XK_RETURN, XK_E, XK_Q, XK_T, XK_L, XK_V, XK_K, XK_TAB] {
            grab(&self.conn, self.root, sym, ModMask::M4, &self.keycodes);
        }
        for sym in [XK_1, XK_2, XK_3, XK_4] {
            grab(&self.conn, self.root, sym, ModMask::M4, &self.keycodes);
            grab(&self.conn, self.root, sym, ModMask::M4 | ModMask::SHIFT, &self.keycodes);
        }
        // Super + Shift + S (region screenshot)
        grab(&self.conn, self.root, XK_S, ModMask::M4 | ModMask::SHIFT, &self.keycodes);
        // Print (full screenshot)
        grab(&self.conn, self.root, XK_PRINT, ModMask::from(0u16), &self.keycodes);
        // Ctrl + Alt + T (terminal) and Ctrl + Alt + Del (power)
        grab(&self.conn, self.root, XK_RETURN, ModMask::CONTROL | ModMask::M1, &self.keycodes);
        grab(&self.conn, self.root, XK_DELETE, ModMask::CONTROL | ModMask::M1, &self.keycodes);
        // Media / brightness keys
        for sym in [XF86_AUDIO_RAISE, XF86_AUDIO_LOWER, XF86_AUDIO_MUTE, XF86_AUDIO_PLAY, XF86_MON_BRIGHTNESS_UP, XF86_MON_BRIGHTNESS_DOWN] {
            grab(&self.conn, self.root, sym, ModMask::from(0u16), &self.keycodes);
        }

        // Manage windows that are already mapped (WM restart / shell order)
        let children = self
            .conn
            .query_tree(self.root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.children)
            .unwrap_or_default();
        let mut to_manage = Vec::new();
        for w in children {
            let attrs = self
                .conn
                .get_window_attributes(w)
                .ok()
                .and_then(|c| c.reply().ok());
            if let Some(attrs) = attrs {
                if attrs.map_state == MapState::VIEWABLE && !attrs.override_redirect {
                    to_manage.push(w);
                }
            }
        }
        for w in to_manage {
            let _ = self.manage(w);
        }

        self.conn.flush()?;
        Ok(())
    }

    fn set_cardinal(&self, win: Window, prop: Atom, val: u32) -> Res<()> {
        self.conn.change_property32(
            PropMode::REPLACE,
            win,
            prop,
            AtomEnum::CARDINAL,
            &[val],
        )?;
        Ok(())
    }

    fn frame_geom(&self, frame: Window) -> Res<(i16, i16, u16, u16)> {
        let g = self.conn.get_geometry(frame)?.reply()?;
        Ok((g.x, g.y, g.width, g.height))
    }

    fn idx_of(&self, client: Window) -> Option<usize> {
        self.windows.iter().position(|w| w.client == client)
    }

    fn idx_by_titlebar(&self, win: Window) -> Option<usize> {
        self.windows.iter().position(|w| w.titlebar == win)
    }

    fn idx_by_grip(&self, win: Window) -> Option<(usize, Dir)> {
        for (i, w) in self.windows.iter().enumerate() {
            for &(g, d) in &w.grips {
                if g == win {
                    return Some((i, d));
                }
            }
        }
        None
    }

    fn get_prop32(&self, win: Window, prop: Atom, type_: AtomEnum) -> Vec<u32> {
        self.conn
            .get_property(false, win, prop, type_, 0, 1024)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    fn window_types(&self, win: Window) -> Vec<Atom> {
        self.get_prop32(win, self.atoms.net_wm_window_type, AtomEnum::ATOM)
    }

    fn window_title(&self, win: Window) -> String {
        if let Ok(cookie) = self.conn.get_property(
            false,
            win,
            self.atoms.net_wm_name,
            self.atoms.utf8_string,
            0,
            1024,
        ) {
            if let Ok(reply) = cookie.reply() {
                if !reply.value.is_empty() {
                    return String::from_utf8_lossy(&reply.value).to_string();
                }
            }
        }
        if let Ok(cookie) =
            self.conn
                .get_property(false, win, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 1024)
        {
            if let Ok(reply) = cookie.reply() {
                if !reply.value.is_empty() {
                    return String::from_utf8_lossy(&reply.value).to_string();
                }
            }
        }
        String::new()
    }

    fn window_class(&self, win: Window) -> String {
        if let Ok(cookie) = self.conn.get_property(
            false,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            0,
            1024,
        ) {
            if let Ok(reply) = cookie.reply() {
                if !reply.value.is_empty() {
                    let raw = String::from_utf8_lossy(&reply.value);
                    return raw
                        .split('\0')
                        .filter(|s| !s.trim().is_empty())
                        .last()
                        .unwrap_or("")
                        .trim()
                        .to_lowercase();
                }
            }
        }
        String::new()
    }

    fn update_client_list(&mut self) -> Res<()> {
        let mut list: Vec<Window> = self.windows.iter().map(|w| w.client).collect();
        for &c in &self.csd_clients {
            if !list.contains(&c) { list.push(c); }
        }
        self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_client_list,
            AtomEnum::WINDOW,
            &list,
        )?;
        Ok(())
    }

    fn update_wm_state(&mut self, idx: usize) -> Res<()> {
        let w = self.windows[idx].clone();
        let mut states = Vec::new();
        if w.maximized {
            states.push(self.atoms.net_wm_state_max_h);
            states.push(self.atoms.net_wm_state_max_v);
        }
        if w.minimized {
            states.push(self.atoms.net_wm_state_hidden);
        }
        self.conn.change_property32(
            PropMode::REPLACE,
            w.client,
            self.atoms.net_wm_state,
            AtomEnum::ATOM,
            &states,
        )?;
        self.conn.change_property32(
            PropMode::REPLACE,
            w.client,
            self.atoms.net_wm_desktop,
            AtomEnum::CARDINAL,
            &[w.desktop],
        )?;
        Ok(())
    }

    fn raise_overlays(&self) {
        for &w in &self.overlays {
            let _ = self.conn.configure_window(
                w,
                &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
            );
        }
        for &w in &self.backgrounds {
            let _ = self.conn.configure_window(
                w,
                &ConfigureWindowAux::new().stack_mode(StackMode::BELOW),
            );
            let _ = self.conn.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW));
        }
    }

    fn draw_titlebar(&self, idx: usize) -> Res<()> {
        let w = &self.windows[idx];
        let active = self.active == Some(w.client);
        let g = self.conn.get_geometry(w.titlebar)?.reply()?;
        let tw = g.width as i32;
        let th = TITLE_H as i32;
        let tw_u = g.width;

        let mut surface = ImageSurface::create(CairoFormat::Rgb24, tw.max(1), th.max(1))?;
        let cr = CairoContext::new(&surface)?;

        // Background: graphite titlebar (#14171D), no blue accents.
        cr.set_source_rgb(0x14 as f64 / 255.0, 0x17 as f64 / 255.0, 0x1D as f64 / 255.0);
        cr.rectangle(0.0, 0.0, tw as f64, th as f64);
        cr.fill()?;
        // Bottom border (#232730).
        cr.set_source_rgb(0x23 as f64 / 255.0, 0x27 as f64 / 255.0, 0x30 as f64 / 255.0);
        cr.rectangle(0.0, (th - 1) as f64, tw as f64, 1.0);
        cr.fill()?;

        // Geometry constants shared with the hit-testing in handle().
        let th_f = th as f64;
        let cy = th_f / 2.0;
        let bw = BTN_W;
        let close_x = tw as f64 - bw;
        let max_x = close_x - bw;
        let min_x = max_x - bw;
        let hover = self.windows[idx].hover;
        let btn_rects = [(1u8, min_x), (2u8, max_x), (3u8, close_x)];
        for (id, bx) in btn_rects {
            let cx = bx + bw / 2.0;
            if hover == id {
                let (r, gg, b) = if id == 3 { (0.89, 0.29, 0.35) } else { (0.61, 0.64, 0.69) };
                cr.set_source_rgba(r, gg, b, if id == 3 { 0.85 } else { 0.42 });
                rounded_rect(&cr, bx + 4.0, 4.0, bw - 8.0, th_f - 8.0, 7.0);
                cr.fill()?;
            }
            let fg = if active || hover == id { (0.973f64, 0.980, 0.988) } else { (0.66, 0.72, 0.84) };
            cr.set_source_rgb(fg.0, fg.1, fg.2);
            cr.set_line_width(1.6);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            match id {
                1 => { // minimize: 10 px line, vertically centred
                    cr.move_to(cx - 5.0, cy + 0.5);
                    cr.line_to(cx + 5.0, cy + 0.5);
                    cr.stroke()?;
                }
                2 => { // maximize: 10x10 square, centred
                    cr.rectangle(cx - 5.0, cy - 5.0, 10.0, 10.0);
                    cr.stroke()?;
                }
                _ => { // close: 10x10 cross, centred
                    cr.move_to(cx - 5.0, cy - 5.0);
                    cr.line_to(cx + 5.0, cy + 5.0);
                    cr.move_to(cx + 5.0, cy - 5.0);
                    cr.line_to(cx - 5.0, cy + 5.0);
                    cr.stroke()?;
                }
            }
        }
        // Application icon tile on the left, vertically centred.
        let icon_size = 20.0;
        let icon_x = 14.0;
        let icon_y = (th_f - icon_size) / 2.0;
        // Real application icon from /usr/share/icons/hicolor/scalable/apps/.
        let icon_path = resolve_icon_path(&w.wm_class, &w.title);
        let icon_surface = icon_path.as_deref().and_then(load_icon_surface);
        if let Some(surf) = icon_surface {
            let _ = cr.set_source_surface(&surf, icon_x, icon_y);
            let _ = cr.paint();
        } else {
            rounded_rect(&cr, icon_x, icon_y, icon_size, icon_size, 6.0);
            cr.set_source_rgba(0.61, 0.64, 0.69, if active { 0.95 } else { 0.55 });
            cr.fill()?;
            let glyph = match w.title.as_str() {
                t if t.starts_with("VTerminal") => ">_",
                t if t.starts_with("Files") => "▤",
                t if t.starts_with("Settings") => "⚙",
                t if t.starts_with("Monitor") => "▥",
                t if t.starts_with("Notes") => "✎",
                t if t.starts_with("Volzhskiy") => "⟳",
                _ => "",
            };
            let icon_text = if !glyph.is_empty() {
                glyph.to_string()
            } else {
                w.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into())
            };
            let ilayout = create_layout(&cr);
            ilayout.set_font_description(Some(&FontDescription::from_string("Inter Bold 9")));
            ilayout.set_text(&icon_text);
            let (_, iink) = ilayout.pixel_extents();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.move_to(
                icon_x + icon_size / 2.0 - (iink.x() as f64 + iink.width() as f64 / 2.0),
                icon_y + icon_size / 2.0 - (iink.y() as f64 + iink.height() as f64 / 2.0),
            );
            show_layout(&cr, &ilayout);
        }

        // Title text: Inter SemiBold 13, single line, ellipsized, vertically
        // centred by its ink box so it lines up with the window buttons.
        let text_x = icon_x + icon_size + 10.0;
        let avail = (min_x - 10.0) - text_x;
        if avail > 24.0 {
            let layout = create_layout(&cr);
            layout.set_font_description(Some(&FontDescription::from_string("Inter SemiBold 13")));
            layout.set_text(&w.title);
            layout.set_ellipsize(pango::EllipsizeMode::End);
            layout.set_width((avail as i32) * pango::SCALE);
            let (_, ink) = layout.pixel_extents();
            let ty = (th_f - ink.height() as f64) / 2.0 - ink.y() as f64;
            let (tr, tg, tb) = if active { (0xF8, 0xFA, 0xFC) } else { (0xC9, 0xD6, 0xF5) };
            cr.set_source_rgb(tr as f64 / 255.0, tg as f64 / 255.0, tb as f64 / 255.0);
            cr.move_to(text_x, ty);
            show_layout(&cr, &layout);
        }
        drop(cr);
        surface.flush();
        let data = surface.data()?.to_vec();
        drop(surface);
        self.conn.put_image(ImageFormat::Z_PIXMAP, w.titlebar, self.gc, tw_u, TITLE_H, 0, 0, 0, 24, &data)?;
        Ok(())
    }

    fn redraw_all(&mut self) -> Res<()> {
        let active = self.active;
        for i in 0..self.windows.len() {
            let w = self.windows[i].clone();
            let is_active = active == Some(w.client);
            let border = if is_active { C_ACCENT } else { C_BORDER };
            let _ = self.conn.change_window_attributes(
                w.frame,
                &ChangeWindowAttributesAux::new().background_pixel(border),
            );
            let _ = self.conn.clear_area(false, w.frame, 0, 0, 0, 0);
            let _ = self.draw_titlebar(i);
        }
        self.conn.flush()?;
        Ok(())
    }

    fn layout_frame(&mut self, idx: usize) -> Res<()> {
        let w = self.windows[idx].clone();
        let g = self.conn.get_geometry(w.frame)?.reply()?;
        let (fw, fh) = (g.width, g.height);
        if fw < 10 || fh < TITLE_H + 4 {
            return Ok(());
        }
        let tw = fw - 2;
        let cw = fw - 2;
        let ch = fh - TITLE_H - 2;
        self.conn.configure_window(
            w.titlebar,
            &ConfigureWindowAux::new()
                .x(1i32)
                .y(1i32)
                .width(tw as u32)
                .height(TITLE_H as u32),
        )?;
        self.conn.configure_window(
            w.client,
            &ConfigureWindowAux::new()
                .x(1i32)
                .y(1i32 + TITLE_H as i32)
                .width(cw as u32)
                .height(ch as u32),
        )?;
        let rects = grip_rects(fw, fh);
        for (gw, d) in &w.grips {
            if let Some((_, x, y, rw, rh)) = rects.iter().find(|(rd, ..)| rd == d) {
                let _ = self.conn.configure_window(
                    *gw,
                    &ConfigureWindowAux::new()
                        .x(*x as i32)
                        .y(*y as i32)
                        .width(*rw as u32)
                        .height(*rh as u32),
                );
            }
        }
        self.conn.flush()?;
        Ok(())
    }

    fn apply_rounded_shape(&mut self, frame: Window, fw: u16, fh: u16) {
        use x11rb::protocol::shape::{self as xshape, SK, SO};
        use x11rb::protocol::xproto::Rectangle;
        if self.shape_cache.get(&frame) == Some(&(fw, fh)) {
            return;
        }
        self.shape_cache.insert(frame, (fw, fh));
        let radius: usize = 12;
        if fw < (radius as u16 * 2) || fh < (radius as u16 * 2) {
            return;
        }
        let r = radius;
        let mut insets: Vec<usize> = Vec::with_capacity(fh as usize);
        for y in 0..fh as usize {
            let d = if y < r {
                y
            } else if y >= fh as usize - r {
                fh as usize - 1 - y
            } else {
                r // middle -> inset 0 path handled below
            };
            let inset = if y >= r && y < fh as usize - r {
                0usize
            } else {
                let yc = d as f64 + 0.5;
                let center = r as f64;
                let dy = (yc - center).abs();
                let half = (r as f64 * r as f64 - dy * dy).sqrt();
                let ins = r as f64 - half;
                ins.round() as usize
            };
            insets.push(inset);
        }
        let mut rects: Vec<Rectangle> = Vec::new();
        let mut i = 0usize;
        while i < fh as usize {
            let inset = insets[i];
            let mut j = i + 1;
            while j < fh as usize && insets[j] == inset {
                j += 1;
            }
            let width = (fw as usize).saturating_sub(inset * 2);
            if width > 0 {
                rects.push(Rectangle {
                    x: inset as i16,
                    y: i as i16,
                    width: width as u16,
                    height: (j - i) as u16,
                });
            }
            i = j;
        }
        if rects.is_empty() {
            return;
        }
        let _ = xshape::rectangles(
            &self.conn,
            SO::SET,
            SK::BOUNDING,
            x11rb::protocol::xproto::ClipOrdering::UNSORTED,
            frame,
            0,
            0,
            &rects,
        );
        let _ = self.conn.flush();
    }

    fn is_csd(&self, client: Window) -> bool {
        // Our own apps always use the compact WM graphite titlebar, even if
        // they advertise CSD or _GTK_FRAME_EXTENTS.
        let cls = self.window_class(client).to_lowercase();
        let title_l = self.window_title(client).to_lowercase();
        let forced = [
            "volga-files",
            "volga-settings",
            "volga-installer",
            "v_ups",
            "vterminal",
            "volga-notes",
            "volga-monitor",
        ];
        if forced.iter().any(|n| cls.contains(n) || title_l.contains(n)) {
            return false;
        }
        if let Ok(a) = self.conn.intern_atom(false, b"_GTK_FRAME_EXTENTS") {
            if let Ok(r) = a.reply() {
                if let Ok(p) = self.conn.get_property(false, client, r.atom, AtomEnum::ANY, 0, 4) {
                    if let Ok(rep) = p.reply() {
                        if let Some(vals) = rep.value32() {
                            let v: Vec<u32> = vals.collect();
                            if v.len() >= 4 && v.iter().any(|&x| x != 0) {
                                return true;
                            }
                        }
                    }
                }
            }
        }
        if let Ok(p) = self.conn.get_property(false, client, self.atoms.motif_wm_hints, AtomEnum::ANY, 0, 5) {
            if let Ok(rep) = p.reply() {
                if let Some(vals) = rep.value32() {
                    let v: Vec<u32> = vals.collect();
                    if v.len() >= 3 && (v[0] & 2) != 0 && v[2] == 0 {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn manage(&mut self, client: Window) -> Res<()> {
        if self.idx_of(client).is_some() {
            let _ = self.conn.map_window(client);
            return Ok(());
        }
        let attrs = self.conn.get_window_attributes(client)?.reply()?;
        if attrs.override_redirect {
            let _ = self.conn.map_window(client);
            return Ok(());
        }
        let types = self.window_types(client);
        let title = self.window_title(client);
        let wm_class = self.window_class(client);
        let is_desktop = types.contains(&self.atoms.net_wm_window_type_desktop)
            || title.starts_with("sura-desktop");
        let is_dock = types.contains(&self.atoms.net_wm_window_type_dock)
            || title.starts_with("sura-panel")
            || title.starts_with("sura-dock");

        if is_desktop || is_dock {
            let geom = self.conn.get_geometry(client)?.reply()?;
            if is_desktop {
                let _ = self.conn.configure_window(
                    client,
                    &ConfigureWindowAux::new()
                        .x(0)
                        .y(0)
                        .width(self.screen_w as u32)
                        .height(self.screen_h as u32)
                        .stack_mode(StackMode::BELOW),
                );
                if !self.backgrounds.contains(&client) {
                    self.backgrounds.push(client);
                }
            }
            if is_dock {
                let (x, y) = if title.starts_with("sura-panel") {
                    (0i32, 0i32)
                } else if title.starts_with("sura-dock") {
                    (0i32, (self.screen_h as i32 - geom.height as i32).max(0))
                } else {
                    (geom.x as i32, geom.y as i32)
                };
                let _ = self.conn.configure_window(
                    client,
                    &ConfigureWindowAux::new()
                        .x(x)
                        .y(y)
                        .stack_mode(StackMode::ABOVE),
                );
                if !self.overlays.contains(&client) {
                    self.overlays.push(client);
                }
            }
            let _ = self.conn.map_window(client);
            // Mapping raises a window above its siblings, so lower the desktop
            // again right after mapping. It must never cover apps or panels.
            if is_desktop {
                let _ = self.conn.configure_window(client, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW));
            }
            self.conn.flush()?;
            return Ok(());
        }

        // Frameless popup windows (Sura Launcher and other popup menus)
        let is_popup = title == "Sura Launcher" || title.starts_with("Sura Launcher");
        if is_popup {
            let geom = self.conn.get_geometry(client)?.reply()?;
            let w = geom.width.min(self.screen_w.saturating_sub(40)).max(320);
            let h = geom.height.min(self.screen_h.saturating_sub(TOP_BAR + 40)).max(240);
            let x = ((self.screen_w.saturating_sub(w)) / 2) as i32;
            let y = (TOP_BAR as i32 + 28).min((self.screen_h as i32 - h as i32 - 20).max(TOP_BAR as i32 + 8));
            let _ = self.conn.configure_window(
                client,
                &ConfigureWindowAux::new()
                    .x(x).y(y).width(w as u32).height(h as u32)
                    .border_width(0u32)
                    .stack_mode(StackMode::ABOVE),
            );
            if let Ok(atom) = self.conn.intern_atom(false, b"_NET_WM_WINDOW_TYPE_POPUP_MENU") {
                if let Ok(r) = atom.reply() {
                    let _ = self.conn.change_property32(PropMode::REPLACE, client, self.atoms.net_wm_window_type, AtomEnum::ATOM, &[r.atom]);
                }
            }
            let _ = self.conn.map_window(client);
            let _ = self.conn.set_input_focus(InputFocus::POINTER_ROOT, client, CURRENT_TIME);
            if !self.overlays.contains(&client) { self.overlays.push(client); }
            self.conn.flush()?;
            return Ok(());
        }

        if self.is_csd(client) {
            // Client-side decorations: let the app draw its own titlebar.
            let geom = self.conn.get_geometry(client)?.reply()?;
            let title = self.window_title(client);
            let work_h = self.screen_h.saturating_sub(TOP_BAR + DOCK_H);
            let (nx, ny, nw, nh) = if title.to_lowercase().contains("firefox") {
                self.csd_saved.insert(client, (geom.x as i16, geom.y as i16, geom.width as u16, geom.height as u16));
                self.csd_maximized.insert(client);
                (0i16, TOP_BAR as i16, self.screen_w, work_h)
            } else {
                let mut w = geom.width.max(640) as u32;
                let mut h = geom.height.max(420) as u32;
                if w > self.screen_w as u32 * 8 / 10 { w = self.screen_w as u32 * 8 / 10; }
                if h > work_h as u32 * 8 / 10 { h = work_h as u32 * 8 / 10; }
                let offset = (self.windows.len() as i32) * 24;
                let x = (self.screen_w as i32 - w as i32) / 2;
                let y = (((self.screen_h as i32 - h as i32) / 2).max(56)) + offset;
                (x as i16, y as i16, w as u16, h as u16)
            };
            let _ = self.conn.configure_window(
                client,
                &ConfigureWindowAux::new()
                    .x(nx as i32)
                    .y(ny as i32)
                    .width(nw as u32)
                    .height(nh as u32),
            );
            let _ = self.conn.map_window(client);
            if !self.csd_clients.contains(&client) {
                self.csd_clients.push(client);
            }
            let _ = self.update_client_list();
            self.conn.flush()?;
            return Ok(());
        }

        let geom = self.conn.get_geometry(client)?.reply()?;
        let mut cw = geom.width.max(220);
        let mut ch = geom.height.max(140);
        let mut fx = (geom.x as i16).saturating_sub(1);
        let mut fy = (geom.y as i16).saturating_sub(TITLE_H as i16 + 1);
        // Initial window placement: center inside the work area. Windows are
        // never shrunk below their requested size (Qt apps do not reflow their
        // content when the window is made smaller than their minimum); tall
        // windows keep their height and start right under the top panel.
        if true {
            let work_w = self.screen_w;
            let work_h = self.screen_h.saturating_sub(TOP_BAR + DOCK_H);
            if cw > work_w {
                cw = work_w;
            }
            let max_h = self.screen_h.saturating_sub(TOP_BAR + TITLE_H + 2);
            if ch > max_h {
                ch = max_h.max(140);
            }
            let fw_tmp = cw.saturating_add(2);
            let fh_tmp = ch.saturating_add(TITLE_H).saturating_add(2);
            // Strict centering: ignore any (0,0) request, keep a safe top
            // margin away from the HUD wings, offset each next window by 24 px.
            let offset = (self.windows.len() as i32) * 24;
            fx = ((self.screen_w as i32 - fw_tmp as i32) / 2) as i16;
            fy = (((self.screen_h as i32 - fh_tmp as i32) / 2).max(56) + offset) as i16;
        }
        let fw = cw.saturating_add(2);
        let fh = ch.saturating_add(TITLE_H).saturating_add(2);

        let frame = self.conn.generate_id()?;
        self.conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            frame,
            self.root,
            fx,
            fy,
            fw,
            fh,
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .background_pixel(C_BORDER)
                .event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
        )?;
        let titlebar = self.conn.generate_id()?;
        self.conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            titlebar,
            frame,
            1,
            1,
            fw.saturating_sub(2),
            TITLE_H,
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .background_pixel(C_TITLE_INACTIVE)
                .event_mask(
                    EventMask::EXPOSURE
                        | EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE
                        | EventMask::POINTER_MOTION
                        | EventMask::LEAVE_WINDOW,
                ),
        )?;

        self.conn.reparent_window(client, frame, 1, 1 + TITLE_H as i16)?;
        self.conn.configure_window(
            client,
            &ConfigureWindowAux::new()
                .x(1i32)
                .y(1i32 + TITLE_H as i32)
                .width(cw as u32)
                .height(ch as u32)
                .border_width(0u32),
        )?;
        self.conn.change_window_attributes(
            client,
            &ChangeWindowAttributesAux::new().event_mask(
                EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY | EventMask::BUTTON_PRESS,
            ),
        )?;

        let mut grips = Vec::new();
        for (dir, gx, gy, gw, gh) in grip_rects(fw, fh) {
            let grip = self.conn.generate_id()?;
            self.conn.create_window(
                0,
                grip,
                frame,
                gx,
                gy,
                gw,
                gh,
                0,
                WindowClass::INPUT_ONLY,
                COPY_FROM_PARENT,
                &CreateWindowAux::new().event_mask(
                    EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE
                        | EventMask::POINTER_MOTION,
                ),
            )?;
            grips.push((grip, dir));
        }

        self.apply_rounded_shape(frame, fw, fh);

        self.windows.push(Win {
            client,
            frame,
            titlebar,
            grips: grips.clone(),
            title,
            wm_class,
            desktop: self.current,
            minimized: false,
            maximized: false,
            hover: 0,
            saved: None,
        });
        let idx = self.windows.len() - 1;

        self.conn.map_window(client)?;
        self.conn.map_window(titlebar)?;
        for (g, _) in &grips {
            let _ = self.conn.map_window(*g);
        }
        self.conn.map_window(frame)?;
        self.conn.flush()?;

        self.update_client_list()?;
        self.update_wm_state(idx)?;
        self.activate(Some(client))?;
        self.raise_overlays();
        self.conn.flush()?;
        Ok(())
    }

    fn activate(&mut self, client: Option<Window>) -> Res<()> {
        if let Some(c) = client {
            if let Some(idx) = self.idx_of(c) {
                if self.windows[idx].minimized {
                    self.windows[idx].minimized = false;
                    let _ = self.conn.map_window(self.windows[idx].frame);
                    let _ = self.update_wm_state(idx);
                }
                let target_desktop = self.windows[idx].desktop;
                if target_desktop != self.current {
                    self.set_desktop(target_desktop, false)?;
                }
                self.active = Some(c);
                let frame = self.windows[idx].frame;
                let _ = self.conn.configure_window(
            frame,
            &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
        );
                let _ = self.conn.set_input_focus(InputFocus::PARENT, c, CURRENT_TIME);
                let _ = self.conn.change_property32(
                    PropMode::REPLACE,
                    self.root,
                    self.atoms.net_active_window,
                    AtomEnum::WINDOW,
                    &[c],
                );
                self.redraw_all()?;
                self.raise_overlays();
                self.conn.flush()?;
                return Ok(());
            }
        }
        self.active = None;
        let _ = self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_active_window,
            AtomEnum::WINDOW,
            &[0],
        );
        let _ = self
            .conn
            .set_input_focus(InputFocus::POINTER_ROOT, self.root, CURRENT_TIME);
        self.redraw_all()?;
        self.conn.flush()?;
        Ok(())
    }

    fn set_desktop(&mut self, d: u32, focus: bool) -> Res<()> {
        if d >= DESKTOPS {
            return Ok(());
        }
        if d == self.current && !focus {
            return Ok(());
        }
        self.current = d;
        self.set_cardinal(self.root, self.atoms.net_current_desktop, d)?;
        for i in 0..self.windows.len() {
            let w = self.windows[i].clone();
            if w.minimized {
                continue;
            }
            if w.desktop == d {
                let _ = self.conn.map_window(w.frame);
            } else {
                let _ = self.conn.unmap_window(w.frame);
            }
        }
        if focus {
            let next = self
                .windows
                .iter()
                .find(|w| w.desktop == d && !w.minimized)
                .map(|w| w.client);
            if next.is_some() {
                self.activate(next)?;
            } else {
                self.activate(None)?;
            }
        } else {
            self.redraw_all()?;
        }
        self.raise_overlays();
        self.conn.flush()?;
        Ok(())
    }

    fn minimize_idx(&mut self, idx: usize) -> Res<()> {
        if self.windows[idx].minimized {
            return Ok(());
        }
        self.windows[idx].minimized = true;
        let client = self.windows[idx].client;
        let frame = self.windows[idx].frame;
        let _ = self.conn.unmap_window(frame);
        let _ = self.update_wm_state(idx);
        if self.active == Some(client) {
            let next = self
                .windows
                .iter()
                .find(|w| w.client != client && w.desktop == self.current && !w.minimized)
                .map(|w| w.client);
            self.activate(next)?;
        }
        self.conn.flush()?;
        Ok(())
    }

    fn toggle_maximize(&mut self, idx: usize) -> Res<()> {
        let w = self.windows[idx].clone();
        let (fx, fy, fw, fh) = self.frame_geom(w.frame)?;
        if w.maximized {
            if let Some((sx, sy, sw, sh)) = w.saved {
                self.windows[idx].maximized = false;
                self.windows[idx].saved = None;
                self.conn.configure_window(
                    w.frame,
                    &ConfigureWindowAux::new()
                        .x(sx as i32)
                        .y(sy as i32)
                        .width(sw as u32)
                        .height(sh as u32),
                )?;
                    self.layout_frame(idx)?;
            }
        } else {
            self.windows[idx].saved = Some((fx, fy, fw, fh));
            self.windows[idx].maximized = true;
            let wh = self.screen_h.saturating_sub(TOP_BAR + DOCK_H);
            self.conn.configure_window(
                w.frame,
                &ConfigureWindowAux::new()
                    .x(0i32)
                    .y(TOP_BAR as i32)
                    .width(self.screen_w as u32)
                    .height(wh as u32),
            )?;
            self.layout_frame(idx)?;
        }
        let _ = self.update_wm_state(idx);
        self.conn.flush()?;
        Ok(())
    }

    fn tile(&mut self, client: Window, dir: Dir) -> Res<()> {
        let Some(idx) = self.idx_of(client) else { return Ok(()) };
        self.activate(Some(client))?;
        let w = self.windows[idx].clone();
        let (fx, fy, fw, fh) = self.frame_geom(w.frame)?;
        let saved = w.saved.unwrap_or((fx, fy, fw, fh));
        let wh = self.screen_h.saturating_sub(TOP_BAR + DOCK_H);
        let half = self.screen_w / 2;
        let (nx, ny, nw, nh) = match dir {
            Dir::N => (0i16, TOP_BAR as i16, self.screen_w, wh),
            Dir::W => (0i16, TOP_BAR as i16, half, wh),
            Dir::E => (half as i16, TOP_BAR as i16, self.screen_w - half, wh),
            _ => (fx, fy, fw, fh),
        };
        self.windows[idx].saved = Some(saved);
        self.windows[idx].maximized = dir == Dir::N;
        self.windows[idx].minimized = false;
        self.conn.configure_window(
            w.frame,
            &ConfigureWindowAux::new()
                .x(nx as i32)
                .y(ny as i32)
                .width(nw as u32)
                .height(nh as u32),
        )?;
        self.layout_frame(idx)?;
        let _ = self.update_wm_state(idx);
        self.conn.flush()?;
        Ok(())
    }

    fn cycle_windows(&mut self) -> Res<()> {
        let visible: Vec<Window> = self
            .windows
            .iter()
            .filter(|w| w.desktop == self.current && !w.minimized)
            .map(|w| w.client)
            .collect();
        if visible.is_empty() {
            return Ok(());
        }
        let next = match self.active.and_then(|a| visible.iter().position(|&c| c == a)) {
            Some(i) => visible[(i + 1) % visible.len()],
            None => visible[0],
        };
        self.activate(Some(next))
    }

    fn close_client(&mut self, client: Window) -> Res<()> {
        let protocols = self.get_prop32(client, self.atoms.wm_protocols, AtomEnum::ATOM);
        if protocols.contains(&self.atoms.wm_delete) {
            let ev = ClientMessageEvent::new(
                32,
                client,
                self.atoms.wm_protocols,
                [self.atoms.wm_delete, CURRENT_TIME, 0, 0, 0],
            );
            let _ = self.conn.send_event(false, client, EventMask::NO_EVENT, ev);
        } else {
            let _ = self.conn.kill_client(client);
        }
        self.conn.flush()?;
        Ok(())
    }

    fn close_active(&mut self) -> Res<()> {
        if let Some(c) = self.active {
            self.close_client(c)?;
        }
        Ok(())
    }

    fn launch_terminal(&self) {
        let candidates = ["/usr/bin/vterminal", "/usr/bin/xterm"];
        for c in candidates {
            if std::path::Path::new(c).exists() && Command::new(c).spawn().is_ok() {
                return;
            }
        }
    }

    fn toggle_launcher(&self) {
        // The shell polls this flag file and toggles the application launcher.
        let _ = std::fs::write("/tmp/sura-shell-toggle", b"1");
    }

    fn next_window_for_remove(&self, removed: Window) -> Option<Window> {
        self.windows
            .iter()
            .find(|w| w.client != removed && w.desktop == self.current && !w.minimized)
            .map(|w| w.client)
    }

    fn unmanage(&mut self, client: Window) -> Res<()> {
        let Some(idx) = self.idx_of(client) else { return Ok(()) };
        let w = self.windows.remove(idx);
        if self.active == Some(client) {
            self.active = None;
            let next = self
                .windows
                .iter()
                .find(|x| x.desktop == self.current && !x.minimized)
                .map(|x| x.client);
            if let Some(n) = next {
                let _ = self.activate(Some(n));
            } else {
                let _ = self.activate(None);
            }
        }
        self.shape_cache.remove(&w.frame);
        let _ = self.conn.destroy_window(w.frame);
        let _ = self.update_client_list();
        self.redraw_all()?;
        self.raise_overlays();
        self.conn.flush()?;
        Ok(())
    }

    fn on_configure_request(&mut self, e: &ConfigureRequestEvent) -> Res<()> {
        let win = e.window;
        if let Some(idx) = self.idx_of(win) {
            let w = self.windows[idx].clone();
            let (mut fx, mut fy, mut fw, mut fh) = self.frame_geom(w.frame)?;
            let mask = e.value_mask;
            if mask.contains(ConfigWindow::X) {
                if e.x == 0 {
                    fx = ((self.screen_w as i32 - fw as i32) / 2) as i16;
                } else {
                    fx = (e.x as i16).saturating_sub(1);
                }
            }
            if mask.contains(ConfigWindow::Y) {
                if e.y == 0 {
                    let offset = (idx as i32) * 24;
                    fy = (((self.screen_h as i32 - fh as i32) / 2).max(56) + offset) as i16;
                } else {
                    fy = (e.y as i16).saturating_sub(TITLE_H as i16 + 1);
                }
            }
            if mask.contains(ConfigWindow::WIDTH) {
                fw = (e.width as u16).max(220).saturating_add(2);
            }
            if mask.contains(ConfigWindow::HEIGHT) {
                fh = (e.height as u16)
                    .max(140)
                    .saturating_add(TITLE_H)
                    .saturating_add(2);
            }
            self.windows[idx].maximized = false;
            self.conn.configure_window(
                w.frame,
                &ConfigureWindowAux::new()
                    .x(fx as i32)
                    .y(fy as i32)
                    .width(fw as u32)
                    .height(fh as u32),
            )?;
            self.layout_frame(idx)?;
            let _ = self.update_wm_state(idx);
            self.conn.flush()?;
            return Ok(());
        }
        // Unmanaged window (dock / desktop / override-redirect-like): honor request.
        // The fullscreen desktop stays glued to the screen bottom of the stack.
        if self.backgrounds.contains(&win) {
            let _ = self.conn.configure_window(
                win,
                &ConfigureWindowAux::new()
                    .x(0)
                    .y(0)
                    .width(self.screen_w as u32)
                    .height(self.screen_h as u32),
            );
            let _ = self.conn.configure_window(win, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW));
            self.conn.flush()?;
            return Ok(());
        }
        let mut aux = ConfigureWindowAux::new();
        let mask = e.value_mask;
        if mask.contains(ConfigWindow::X) {
            aux = aux.x(e.x as i32);
        }
        if mask.contains(ConfigWindow::Y) {
            aux = aux.y(e.y as i32);
        }
        if mask.contains(ConfigWindow::WIDTH) {
            aux = aux.width(e.width as u32);
        }
        if mask.contains(ConfigWindow::HEIGHT) {
            aux = aux.height(e.height as u32);
        }
        if mask.contains(ConfigWindow::BORDER_WIDTH) {
            aux = aux.border_width(e.border_width as u32);
        }
        if mask.contains(ConfigWindow::SIBLING) || mask.contains(ConfigWindow::STACK_MODE) {
            // Do not let unmanaged windows reorder above/below managed layers unpredictably.
            if mask.contains(ConfigWindow::STACK_MODE) {
                aux = aux.stack_mode(e.stack_mode);
            }
        }
        let _ = self.conn.configure_window(win, &aux);
        self.conn.flush()?;
        Ok(())
    }

    fn on_client_message(&mut self, e: &ClientMessageEvent) -> Res<()> {
        let data = e.data.as_data32();
        if e.format != 32 {
            return Ok(());
        }
        if e.type_ == self.atoms.net_current_desktop {
            self.set_desktop(data[0], true)?;
        } else if e.type_ == self.atoms.net_active_window {
            if data[0] != 0 && self.idx_of(data[0]).is_some() {
                self.activate(Some(data[0]))?;
                if let Some(idx) = self.idx_of(data[0]) {
                    let frame = self.windows[idx].frame;
                    let _ = self.conn.configure_window(
                        frame,
                        &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                    );
                }
            }
        } else if e.type_ == self.atoms.net_close_window {
            self.close_client(data[0])?;
        } else if e.type_ == self.atoms.wm_change_state {
            if data[0] == 3 {
                if let Some(idx) = self.idx_of(e.window) {
                    self.minimize_idx(idx)?;
                } else if self.csd_maximized.contains(&e.window) || true {
                    // CSD clients (e.g. Firefox) handle their own minimize button.
                    let _ = self.conn.unmap_window(e.window);
                    self.conn.flush()?;
                }
            }
        } else if e.type_ == self.atoms.net_wm_state {
            let action = data[0];
            let atoms = [data[1], data[2]];
            let has_max = atoms.iter().any(|&a| a == self.atoms.net_wm_state_max_h || a == self.atoms.net_wm_state_max_v);
            let has_hidden = atoms.iter().any(|&a| a == self.atoms.net_wm_state_hidden);
            if has_max {
                if let Some(idx) = self.idx_of(e.window) {
                    let currently = self.windows[idx].maximized;
                    let want = match action {
                        1 => true,
                        0 => false,
                        2 => !currently,
                        _ => currently,
                    };
                    if want != currently {
                        self.toggle_maximize(idx)?;
                    }
                } else {
                    let currently = self.csd_maximized.contains(&e.window);
                    let want = match action {
                        1 => true,
                        0 => false,
                        2 => !currently,
                        _ => currently,
                    };
                    if want && !currently {
                        if let Ok(g) = self.conn.get_geometry(e.window)?.reply() {
                            self.csd_saved.insert(e.window, (g.x as i16, g.y as i16, g.width as u16, g.height as u16));
                        }
                        let work_h = self.screen_h.saturating_sub(TOP_BAR + DOCK_H);
                        let _ = self.conn.configure_window(
                            e.window,
                            &ConfigureWindowAux::new()
                                .x(0)
                                .y(TOP_BAR as i32)
                                .width(self.screen_w as u32)
                                .height(work_h as u32),
                        );
                        self.csd_maximized.insert(e.window);
                        let _ = self.conn.change_property32(
                            PropMode::REPLACE,
                            e.window,
                            self.atoms.net_wm_state,
                            AtomEnum::ATOM,
                            &[self.atoms.net_wm_state_max_h, self.atoms.net_wm_state_max_v],
                        );
                    } else if !want && currently {
                        if let Some((x, y, w, h)) = self.csd_saved.remove(&e.window) {
                            let _ = self.conn.configure_window(
                                e.window,
                                &ConfigureWindowAux::new()
                                    .x(x as i32)
                                    .y(y as i32)
                                    .width(w as u32)
                                    .height(h as u32),
                            );
                        }
                        self.csd_maximized.remove(&e.window);
                        let _ = self.conn.change_property32(
                            PropMode::REPLACE,
                            e.window,
                            self.atoms.net_wm_state,
                            AtomEnum::ATOM,
                            &[],
                        );
                    }
                }
            }
            if has_hidden {
                if let Some(idx) = self.idx_of(e.window) {
                    if action != 0 {
                        self.minimize_idx(idx)?;
                    }
                } else if action != 0 {
                    let _ = self.conn.unmap_window(e.window);
                    let _ = self.conn.change_property32(
                        PropMode::REPLACE,
                        e.window,
                        self.atoms.net_wm_state,
                        AtomEnum::ATOM,
                        &[self.atoms.net_wm_state_hidden],
                    );
                } else {
                    let _ = self.conn.map_window(e.window);
                    let _ = self.conn.change_property32(
                        PropMode::REPLACE,
                        e.window,
                        self.atoms.net_wm_state,
                        AtomEnum::ATOM,
                        &[],
                    );
                }
            }
        } else if e.type_ == self.atoms.net_wm_desktop {
            if let Some(idx) = self.idx_of(e.window) {
                if data[0] < DESKTOPS {
                    self.windows[idx].desktop = data[0];
                    let _ = self.update_wm_state(idx);
                    if data[0] == self.current {
                        let _ = self.conn.map_window(self.windows[idx].frame);
                    } else {
                        let _ = self.conn.unmap_window(self.windows[idx].frame);
                    }
                    self.conn.flush()?;
                }
            }
        }
        self.conn.flush()?;
        Ok(())
    }

    fn take_screenshot(&self, region: bool) {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/root".to_string());
        let dir = format!("{}/Изображения/Screenshots", home);
        let _ = std::fs::create_dir_all(&dir);
        let now = chrono_like_timestamp();
        let path = format!("{}/Screenshot_{}.png", dir, now);
        let mut cmd = std::process::Command::new("scrot");
        if region {
            cmd.arg("-s");
        }
        cmd.arg(&path);
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            // copy to clipboard
            if let Ok(data) = std::fs::read(&path) {
                let mut clip = std::process::Command::new("xclip")
                    .args(["-selection", "clipboard", "-t", "image/png"])
                    .stdin(std::process::Stdio::piped())
                    .spawn();
                if let Ok(ref mut c) = clip {
                    use std::io::Write;
                    if let Some(stdin) = c.stdin.as_mut() {
                        let _ = stdin.write_all(&data);
                    }
                    let _ = c.wait();
                }
            }
            let _ = std::fs::write("/tmp/sura-toast", format!("Скриншот сохранён: {}", path));
        } else {
            let _ = std::fs::write("/tmp/sura-toast", "Не удалось сделать скриншот".to_string());
        }
    }

    fn on_key_press(&mut self, keycode: u8, state: KeyButMask) -> Res<()> {
        let kc_of = |sym: u32| self.keycodes.get(&sym).copied();
        let is_super = kc_of(XK_SUPER_L) == Some(keycode) || kc_of(XK_SUPER_R) == Some(keycode);
        if is_super {
            self.super_press = Some(Instant::now());
            self.super_used = false;
            return Ok(());
        }
        let super_down = state.contains(KeyButMask::MOD4);
        let alt_down = state.contains(KeyButMask::MOD1);
        let ctrl_down = state.contains(KeyButMask::CONTROL);
        let shift_down = state.contains(KeyButMask::SHIFT);
        if super_down {
            self.super_used = true;
        }
        // Media / brightness keys (no modifier).
        if !super_down && !alt_down && !ctrl_down {
            if kc_of(XF86_AUDIO_RAISE) == Some(keycode) {
                let _ = std::process::Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", "+5%"]).spawn();
                let _ = std::fs::write("/tmp/sura-osd", "volume:+5");
                return Ok(());
            }
            if kc_of(XF86_AUDIO_LOWER) == Some(keycode) {
                let _ = std::process::Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", "-5%"]).spawn();
                let _ = std::fs::write("/tmp/sura-osd", "volume:-5");
                return Ok(());
            }
            if kc_of(XF86_AUDIO_MUTE) == Some(keycode) {
                let _ = std::process::Command::new("pactl").args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"]).spawn();
                let _ = std::fs::write("/tmp/sura-osd", "mute");
                return Ok(());
            }
            if kc_of(XF86_AUDIO_PLAY) == Some(keycode) {
                let _ = std::process::Command::new("playerctl").arg("play-pause").spawn();
                return Ok(());
            }
            if kc_of(XF86_MON_BRIGHTNESS_UP) == Some(keycode) {
                let _ = std::process::Command::new("brightnessctl").args(["set", "+5%"]).spawn();
                let _ = std::fs::write("/tmp/sura-osd", "brightness:+5");
                return Ok(());
            }
            if kc_of(XF86_MON_BRIGHTNESS_DOWN) == Some(keycode) {
                let _ = std::process::Command::new("brightnessctl").args(["set", "5%-"]).spawn();
                let _ = std::fs::write("/tmp/sura-osd", "brightness:-5");
                return Ok(());
            }
        }
        // Print: full screenshot
        if !super_down && !alt_down && !ctrl_down && kc_of(XK_PRINT) == Some(keycode) {
            self.take_screenshot(false);
            return Ok(());
        }
        if alt_down && ctrl_down {
            if kc_of(XK_LEFT) == Some(keycode) {
                let prev = (self.current + DESKTOPS - 1) % DESKTOPS;
                self.set_desktop(prev, true)?;
                return Ok(());
            }
            if kc_of(XK_RIGHT) == Some(keycode) {
                let next = (self.current + 1) % DESKTOPS;
                self.set_desktop(next, true)?;
                return Ok(());
            }
        }
        if alt_down {
            if kc_of(XK_TAB) == Some(keycode) {
                self.cycle_windows()?;
                return Ok(());
            }
            if kc_of(XK_F4) == Some(keycode) {
                self.close_active()?;
                return Ok(());
            }
        }
        if super_down {
            // Super + Shift + 1..4: move active window to desktop
            if shift_down {
                for (i, sym) in [XK_1, XK_2, XK_3, XK_4].iter().enumerate() {
                    if kc_of(*sym) == Some(keycode) {
                        if let Some(c) = self.active {
                            if let Some(idx) = self.idx_of(c) {
                                self.windows[idx].desktop = i as u32;
                                let _ = self.update_wm_state(idx);
                                if i as u32 != self.current {
                                    let _ = self.conn.unmap_window(self.windows[idx].frame);
                                }
                            }
                        }
                        return Ok(());
                    }
                }
                // Super + Shift + S: region screenshot
                if kc_of(XK_S) == Some(keycode) {
                    self.take_screenshot(true);
                    return Ok(());
                }
            }
            for (i, sym) in [XK_1, XK_2, XK_3, XK_4].iter().enumerate() {
                if kc_of(*sym) == Some(keycode) {
                    self.set_desktop(i as u32, true)?;
                    return Ok(());
                }
            }
            if kc_of(XK_Q) == Some(keycode) {
                self.close_active()?;
                return Ok(());
            }
            if kc_of(XK_RETURN) == Some(keycode) {
                self.launch_terminal();
                return Ok(());
            }
            if kc_of(XK_E) == Some(keycode) {
                let _ = std::process::Command::new("/usr/bin/volga-files").spawn();
                return Ok(());
            }
            if kc_of(XK_T) == Some(keycode) {
                if let Some(c) = self.active {
                    // Toggle above state by reading current property.
                    let current = self.get_prop32(c, self.atoms.net_wm_state, AtomEnum::ATOM);
                    let mut next = current.clone();
                    if current.contains(&self.atoms.net_wm_state_above) {
                        next.retain(|&a| a != self.atoms.net_wm_state_above);
                    } else {
                        next.push(self.atoms.net_wm_state_above);
                    }
                    let _ = self.conn.change_property32(
                        PropMode::REPLACE,
                        c,
                        self.atoms.net_wm_state,
                        AtomEnum::ATOM,
                        &next,
                    );
                }
                return Ok(());
            }
            if kc_of(XK_L) == Some(keycode) {
                let _ = std::fs::write("/tmp/sura-shell-lock", b"1");
                return Ok(());
            }
            if kc_of(XK_V) == Some(keycode) {
                let _ = std::fs::write("/tmp/sura-shell-clipboard", b"1");
                return Ok(());
            }
            if kc_of(XK_K) == Some(keycode) {
                let _ = std::fs::write("/tmp/sura-shell-keybinds", b"1");
                return Ok(());
            }
            if kc_of(XK_TAB) == Some(keycode) {
                let _ = std::fs::write("/tmp/sura-shell-overview", b"1");
                return Ok(());
            }
            // Ctrl+Alt+T terminal, Ctrl+Alt+Del power menu handled below via modifiers
            if let Some(c) = self.active {
                if kc_of(XK_LEFT) == Some(keycode) {
                    self.tile(c, Dir::W)?;
                    return Ok(());
                } else if kc_of(XK_RIGHT) == Some(keycode) {
                    self.tile(c, Dir::E)?;
                    return Ok(());
                } else if kc_of(XK_UP) == Some(keycode) {
                    self.tile(c, Dir::N)?;
                    return Ok(());
                } else if kc_of(XK_DOWN) == Some(keycode) {
                    // restore or minimize
                    if let Some(idx) = self.idx_of(c) {
                        if self.windows[idx].maximized {
                            self.toggle_maximize(idx)?;
                        } else {
                            self.minimize_idx(idx)?;
                        }
                    }
                    return Ok(());
                }
            }
            // Super + Ctrl + Left/Right desktop switching
            if ctrl_down {
                if kc_of(XK_LEFT) == Some(keycode) {
                    let prev = (self.current + DESKTOPS - 1) % DESKTOPS;
                    self.set_desktop(prev, true)?;
                    return Ok(());
                }
                if kc_of(XK_RIGHT) == Some(keycode) {
                    let next = (self.current + 1) % DESKTOPS;
                    self.set_desktop(next, true)?;
                    return Ok(());
                }
            }
        }
        // Ctrl + Alt + T (terminal) and Ctrl + Alt + Del (power menu)
        if ctrl_down && alt_down {
            if kc_of(XK_RETURN) == Some(keycode) {
                self.launch_terminal();
                return Ok(());
            }
            if kc_of(XK_DELETE) == Some(keycode) {
                let _ = std::fs::write("/tmp/sura-shell-power", b"1");
                return Ok(());
            }
        }
        Ok(())
    }

    fn on_key_release(&mut self, keycode: u8) -> Res<()> {
        let kc_of = |sym: u32| self.keycodes.get(&sym).copied();
        let is_super = kc_of(XK_SUPER_L) == Some(keycode) || kc_of(XK_SUPER_R) == Some(keycode);
        if is_super {
            if let Some(t) = self.super_press.take() {
                if !self.super_used && t.elapsed() < Duration::from_millis(600) {
                    self.toggle_launcher();
                }
            }
            self.super_used = false;
        }
        Ok(())
    }

    fn apply_screen_size(&mut self, w: u16, h: u16) -> Res<()> {
        if w == self.screen_w && h == self.screen_h { return Ok(()); }
        self.screen_w = w;
        self.screen_h = h;
        let _ = self.conn.change_property32(
            PropMode::REPLACE,
            self.root,
            self.atoms.net_workarea,
            AtomEnum::CARDINAL,
            &[0, 0, w as u32, h as u32],
        );
        for bg in self.backgrounds.clone() {
            let _ = self.conn.configure_window(
                bg,
                &ConfigureWindowAux::new().x(0).y(0).width(w as u32).height(h as u32),
            );
        }
        self.conn.flush()?;
        Ok(())
    }

    fn handle(&mut self, event: Event) -> Res<()> {
        match event {
            Event::MapRequest(e) => {
                self.manage(e.window)?;
            }
            Event::ConfigureRequest(e) => {
                self.on_configure_request(&e)?;
            }
            Event::DestroyNotify(e) => {
                if self.idx_of(e.window).is_some() {
                    self.unmanage(e.window)?;
                } else {
                    self.overlays.retain(|&w| w != e.window);
                    self.backgrounds.retain(|&w| w != e.window);
                    let had_csd = self.csd_clients.contains(&e.window);
                    self.csd_clients.retain(|&w| w != e.window);
                    self.csd_saved.remove(&e.window);
                    self.csd_maximized.remove(&e.window);
                    if had_csd { let _ = self.update_client_list(); }
                }
            }
            Event::ButtonPress(e) => {
                if e.detail == 1 && e.state.contains(KeyButMask::MOD1) {
                    if let Some(idx) = self.idx_of(e.event) {
                        let w = self.windows[idx].clone();
                        self.activate(Some(w.client))?;
                        let (fx, fy, _, _) = self.frame_geom(w.frame)?;
                        let off_x = (e.root_x as i16).wrapping_sub(fx);
                        let off_y = (e.root_y as i16).wrapping_sub(fy);
                        self.drag = Some(Drag { client: w.client, off_x, off_y });
                        let _ = self.conn.grab_pointer(
                            false,
                            e.event,
                            EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
                            GrabMode::ASYNC,
                            GrabMode::ASYNC,
                            NONE,
                            NONE,
                            CURRENT_TIME,
                        );
                        return Ok(());
                    }
                }
                if self.idx_by_titlebar(e.event).is_some() {
                    if e.detail == 1 {
                        let idx = self.idx_by_titlebar(e.event).unwrap();
                        let w = self.windows[idx].clone();
                        let (_, _, fw, _) = self.frame_geom(w.frame)?;
                        let tw = fw.saturating_sub(2);
                        if e.event_x as u16 >= tw.saturating_sub(30) {
                            self.close_client(w.client)?;
                        } else if e.event_x as u16 >= tw.saturating_sub(60) {
                            self.toggle_maximize(idx)?;
                        } else if e.event_x as u16 >= tw.saturating_sub(90) {
                            self.minimize_idx(idx)?;
                        } else {
                            let now = Instant::now();
                            let dbl = matches!(self.last_click, Some((c, t)) if c == w.client && now.duration_since(t) < Duration::from_millis(300));
                            self.last_click = Some((w.client, now));
                            if dbl {
                                self.toggle_maximize(idx)?;
                            } else {
                                self.activate(Some(w.client))?;
                                let (fx, fy, _, _) = self.frame_geom(w.frame)?;
                                let off_x = (e.root_x as i16).wrapping_sub(fx);
                                let off_y = (e.root_y as i16).wrapping_sub(fy);
                                self.drag = Some(Drag {
                                    client: w.client,
                                    off_x,
                                    off_y,
                                });
                                let _ = self.conn.grab_pointer(
                                    false,
                                    e.event,
                                    EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
                                    GrabMode::ASYNC,
                                    GrabMode::ASYNC,
                                    NONE,
                                    NONE,
                                    CURRENT_TIME,
                                );
                            }
                        }
                    }
                } else if let Some((idx, dir)) = self.idx_by_grip(e.event) {
                    if e.detail == 1 {
                        let w = self.windows[idx].clone();
                        self.activate(Some(w.client))?;
                        let (fx, fy, fw, fh) = self.frame_geom(w.frame)?;
                        self.resize = Some(Resize {
                            client: w.client,
                            dir,
                            start_x: e.root_x as i16,
                            start_y: e.root_y as i16,
                            fx,
                            fy,
                            fw,
                            fh,
                        });
                        let _ = self.conn.grab_pointer(
                            false,
                            e.event,
                            EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
                            GrabMode::ASYNC,
                            GrabMode::ASYNC,
                            NONE,
                            NONE,
                            CURRENT_TIME,
                        );
                    }
                } else if self.idx_of(e.event).is_some() {
                    let _ = self.activate(Some(e.event));
                } else if self.backgrounds.contains(&e.event) {
                    // Clicks on the desktop shell must not focus it or raise it.
                    let _ = self.conn.configure_window(e.event, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW));
                    let _ = self.conn.set_input_focus(InputFocus::POINTER_ROOT, self.root, CURRENT_TIME);
                    let _ = self.conn.flush();
                }
            }
            Event::MotionNotify(e) => {
                if let Some(idx) = self.idx_by_titlebar(e.event) {
                    let (_, _, fw, _) = self.frame_geom(self.windows[idx].frame)?;
                    let tw = fw.saturating_sub(2);
                    let x = e.event_x as u16;
                    let hov = if x >= tw.saturating_sub(30) { 3 } else if x >= tw.saturating_sub(60) { 2 } else if x >= tw.saturating_sub(90) { 1 } else { 0 };
                    if self.windows[idx].hover != hov {
                        self.windows[idx].hover = hov;
                        let _ = self.draw_titlebar(idx);
                        let _ = self.conn.flush();
                    }
                }
                if let Some(d) = self.drag {
                    // Event compression: drain all queued MotionNotify events and
                    // move the frame once to the latest pointer position.
                    let (mut rx, mut ry) = (e.root_x, e.root_y);
                    while let Ok(Some(ev)) = self.conn.poll_for_event() {
                        match ev {
                            Event::MotionNotify(m) => {
                                rx = m.root_x;
                                ry = m.root_y;
                            }
                            other => self.pending_events.push_back(other),
                        }
                    }
                    if let Some(idx) = self.idx_of(d.client) {
                        let frame = self.windows[idx].frame;
                        let nx = (rx as i16).wrapping_sub(d.off_x);
                        let ny = (ry as i16).wrapping_sub(d.off_y);
                        let _ = self.conn.configure_window(
                            frame,
                            &ConfigureWindowAux::new().x(nx as i32).y(ny as i32),
                        );
                        let _ = self.conn.flush();
                    }
                } else if let Some(r) = self.resize {
                    if let Some(idx) = self.idx_of(r.client) {
                        let dx = (e.root_x as i16).wrapping_sub(r.start_x) as i32;
                        let dy = (e.root_y as i16).wrapping_sub(r.start_y) as i32;
                        let mut x = r.fx as i32;
                        let mut y = r.fy as i32;
                        let mut w = r.fw as i32;
                        let mut h = r.fh as i32;
                        if matches!(r.dir, Dir::E | Dir::NE | Dir::SE) {
                            w = w.max(320);
                            w = (r.fw as i32 + dx).max(320);
                        }
                        if matches!(r.dir, Dir::W | Dir::NW | Dir::SW) {
                            let nw = (r.fw as i32 - dx).max(320);
                            x = r.fx as i32 + (r.fw as i32 - nw);
                            w = nw;
                        }
                        if matches!(r.dir, Dir::S | Dir::SE | Dir::SW) {
                            h = (r.fh as i32 + dy).max(240);
                        }
                        if matches!(r.dir, Dir::N | Dir::NE | Dir::NW) {
                            let nh = (r.fh as i32 - dy).max(240);
                            y = r.fy as i32 + (r.fh as i32 - nh);
                            h = nh;
                        }
                        let frame = self.windows[idx].frame;
                        let _ = self.conn.configure_window(
                            frame,
                            &ConfigureWindowAux::new()
                                .x(x)
                                .y(y)
                                .width(w as u32)
                                .height(h as u32),
                        );
                        self.windows[idx].maximized = false;
                        self.windows[idx].saved = None;
                        let _ = self.layout_frame(idx);
                        let _ = self.conn.flush();
                    }
                }
            }
            Event::ButtonRelease(_) => {
                if self.drag.is_some() || self.resize.is_some() {
                    self.drag = None;
                    self.resize = None;
                    let _ = self.conn.ungrab_pointer(CURRENT_TIME);
                    let _ = self.conn.flush();
                }
            }
            Event::LeaveNotify(e) => {
                if let Some(idx) = self.idx_by_titlebar(e.event) {
                    if self.windows[idx].hover != 0 {
                        self.windows[idx].hover = 0;
                        let _ = self.draw_titlebar(idx);
                        let _ = self.conn.flush();
                    }
                }
            }
            Event::Expose(e) => {
                if let Some(idx) = self.idx_by_titlebar(e.window) {
                    let _ = self.draw_titlebar(idx);
                    let _ = self.conn.flush();
                }
            }
            Event::PropertyNotify(e) => {
                if e.atom == self.atoms.net_wm_name || e.atom == AtomEnum::WM_NAME.into() {
                    if let Some(idx) = self.idx_of(e.window) {
                        let title = self.window_title(e.window);
                        self.windows[idx].title = title;
                        let _ = self.draw_titlebar(idx);
                        let _ = self.conn.flush();
                    }
                }
            }
            Event::MapNotify(e) => {
                if self.backgrounds.contains(&e.window) {
                    let _ = self.conn.configure_window(e.window, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW));
                    let _ = self.conn.flush();
                }
            }
            Event::ConfigureNotify(e) => {
                if e.window == self.root {
                    let _ = self.apply_screen_size(e.width, e.height);
                } else if self.backgrounds.contains(&e.window) {
                    let _ = self.conn.configure_window(e.window, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW));
                    let _ = self.conn.flush();
                } else if let Some(idx) = self.windows.iter().position(|w| w.frame == e.window || w.client == e.window) {
                    // Only a real size change applies the rounded shape; moves keep it.
                    let is_frame = self.windows[idx].frame == e.window;
                    if is_frame {
                        self.apply_rounded_shape(e.window, e.width, e.height);
                    }
                }
            }
            Event::ClientMessage(e) => {
                self.on_client_message(&e)?;
            }
            Event::KeyPress(e) => {
                self.on_key_press(e.detail, e.state)?;
            }
            Event::KeyRelease(e) => {
                self.on_key_release(e.detail)?;
            }
            _ => {}
        }
        Ok(())
    }
}

fn main() -> Res<()> {
    let (conn, screen_num) = RustConnection::connect(None)?;
    let (root, sw, sh) = {
        let screen = &conn.setup().roots[screen_num];
        (
            screen.root,
            screen.width_in_pixels,
            screen.height_in_pixels,
        )
    };
    let atoms = Atoms::new(&conn)?;
    let gc = conn.generate_id()?;
    conn.create_gc(
        gc,
        root,
        &CreateGCAux::new().foreground(C_TEXT_ACTIVE).line_width(1),
    )?;
    let font = conn.generate_id()?;
    conn.open_font(font, b"fixed")?;

    let mut wm = Wm {
        conn,
        root,
        screen_w: sw,
        screen_h: sh,
        atoms,
        gc,
        font,
        windows: Vec::new(),
        active: None,
        current: 0,
        overlays: Vec::new(),
        backgrounds: Vec::new(),
        drag: None,
        resize: None,
        csd_saved: HashMap::new(),
        csd_maximized: HashSet::new(),
        csd_clients: Vec::new(),
        shape_cache: HashMap::new(),
        pending_events: VecDeque::new(),
        last_click: None,
        super_press: None,
        super_used: false,
        keycodes: HashMap::new(),
    };
    wm.init()?;
    // Background XRandR handler: keep the virtual monitor in sync with the
    // host/QEMU window size so the resolution auto-stretches.
    std::thread::spawn(|| {
        loop {
            let _ = std::process::Command::new("xrandr")
                .args(["--output", "Virtual-1", "--auto"])
                .output();
            let _ = std::process::Command::new("xrandr").arg("--auto").output();
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    eprintln!("sura-wm: started on display {}", std::env::var("DISPLAY").unwrap_or_default());

    loop {
        if let Some(event) = wm.pending_events.pop_front() {
            if let Err(e) = wm.handle(event) {
                eprintln!("sura-wm: event error: {}", e);
            }
        } else {
            match wm.conn.poll_for_event() {
                Ok(Some(event)) => {
                    if let Err(e) = wm.handle(event) {
                        eprintln!("sura-wm: event error: {}", e);
                    }
                }
                Ok(None) => {
                    std::thread::sleep(Duration::from_millis(8));
                }
                Err(e) => {
                    eprintln!("sura-wm: connection error: {}", e);
                    break;
                }
            }
        }
        let new_size = wm
            .conn
            .get_geometry(wm.root)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|g| (g.width, g.height));
        if let Some((w, h)) = new_size {
            let _ = wm.apply_screen_size(w, h);
        }
    }
    Ok(())
}

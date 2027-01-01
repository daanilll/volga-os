use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, ComboBoxText, Entry, FlowBox, Grid,
    Image, Label, ListBox, ListBoxRow, Orientation, Picture, Scale, ScrolledWindow, SpinButton, Stack,
    Switch, TextView,
};
use libadwaita as adw;
use adw::prelude::*;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

const CSS: &str = include_str!("../../sura-theme.css");

fn home() -> String { std::env::var("HOME").unwrap_or_else(|_| "/home/volga".into()) }
fn cfg_dir() -> PathBuf {
    let p = PathBuf::from(home()).join(".config/sura");
    let _ = fs::create_dir_all(&p);
    p
}
fn cfg_path(name: &str) -> PathBuf { cfg_dir().join(name) }
fn write_cfg(name: &str, val: &str) { let _ = fs::write(cfg_path(name), val); }
fn read_cfg(name: &str) -> String { fs::read_to_string(cfg_path(name)).unwrap_or_default().trim().to_string() }
fn cfg_val(name: &str) -> Option<String> {
    let v = read_cfg(name);
    if v.is_empty() { None } else { Some(v) }
}

fn run(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output()
        .map(|o| {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            let e = String::from_utf8_lossy(&o.stderr).to_string();
            if !e.trim().is_empty() { s.push_str(&e); }
            if !o.status.success() {
                let st = format!("[code {}]", o.status.code().unwrap_or(-1));
                if s.trim().is_empty() { s.push_str(&st); }
            }
            s
        })
        .unwrap_or_else(|e| format!("error: {}", e))
}
fn sh(cmd: &str) -> String { run("sh", &["-c", cmd]) }

fn page(title: &str) -> (GtkBox, GtkBox) {
    let outer = GtkBox::new(Orientation::Vertical, 8);
    outer.set_margin_top(12); outer.set_margin_bottom(12);
    outer.set_margin_start(16); outer.set_margin_end(16);
    let lbl = Label::new(Some(title));
    lbl.add_css_class("page-title");
    lbl.set_halign(Align::Start);
    outer.append(&lbl);
    let scroll = ScrolledWindow::new();
    scroll.set_vexpand(true);
    scroll.set_hexpand(true);
    let inner = GtkBox::new(Orientation::Vertical, 8);
    inner.set_margin_bottom(14);
    scroll.set_child(Some(&inner));
    outer.append(&scroll);
    (outer, inner)
}

fn section(parent: &GtkBox, name: &str) {
    let l = Label::new(Some(name));
    l.add_css_class("section-title");
    l.set_halign(Align::Start);
    l.set_margin_top(8);
    parent.append(&l);
}

fn card(parent: &GtkBox) -> GtkBox {
    let c = GtkBox::new(Orientation::Vertical, 6);
    c.add_css_class("card");
    parent.append(&c);
    c
}

fn row(parent: &GtkBox, label: &str, widget: &impl IsA<gtk4::Widget>) {
    let b = GtkBox::new(Orientation::Horizontal, 10);
    let l = Label::new(Some(label));
    l.set_halign(Align::Start);
    l.set_hexpand(true);
    l.set_wrap(true);
    b.append(&l);
    b.append(widget);
    parent.append(&b);
}

fn status_label(parent: &GtkBox) -> Label {
    let l = Label::new(Some(""));
    l.add_css_class("muted");
    l.set_halign(Align::Start);
    l.set_wrap(true);
    parent.append(&l);
    l
}

fn set_status(lbl: &Label, msg: &str) { lbl.set_text(msg); }

// ------------------------- Appearance helpers -------------------------
fn apply_wallpaper(file: &str) -> bool {
    let path = format!("/usr/share/backgrounds/volga/{}", file);
    if !Path::new(&path).exists() {
        return false;
    }
    write_cfg("wallpaper", &path);
    let _ = sh(&format!(
        "gsettings set org.gnome.desktop.background picture-uri 'file://{}' 2>/dev/null || true; \
         gsettings set org.gnome.desktop.background picture-uri-dark 'file://{}' 2>/dev/null || true",
        path, path
    ));
    true
}

fn apply_theme(name: &str, wallpaper: Option<&str>) {
    let key = if name == "Light" { "light" } else { "dark" };
    let scheme = if key == "light" { "prefer-light" } else { "prefer-dark" };
    write_cfg("theme", key);
    let _ = sh(&format!("gsettings set org.gnome.desktop.interface color-scheme '{}' 2>/dev/null || true", scheme));
    let w = wallpaper.map(|s| s.to_string()).unwrap_or_else(|| {
        if key == "light" { "light-01.png".to_string() } else { "dark-01.png".to_string() }
    });
    apply_wallpaper(&w);
}

fn update_picom_config(radius: Option<i32>, opacity: Option<i32>) -> bool {
    let user_cfg = PathBuf::from(home()).join(".config/picom.conf");
    let src = fs::read_to_string(&user_cfg)
        .or_else(|_| fs::read_to_string("/etc/xdg/volga/picom.conf"))
        .unwrap_or_else(|_| {
            "backend = \"xrender\";\nvsync = false;\ncorner-radius = 14;\nshadow = true;\nfading = true;\nblur-background = false;\ninactive-opacity = 1.0;\nframe-opacity = 1.0;\n".to_string()
        });
    let mut out = String::new();
    let mut has_radius = false;
    let mut has_inactive = false;
    let mut has_frame = false;
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("corner-radius") {
            has_radius = true;
            if let Some(r) = radius { out.push_str(&format!("corner-radius = {};\n", r)); continue; }
        }
        if t.starts_with("inactive-opacity") {
            has_inactive = true;
            if let Some(o) = opacity { out.push_str(&format!("inactive-opacity = {:.2};\n", o as f64 / 100.0)); continue; }
        }
        if t.starts_with("frame-opacity") {
            has_frame = true;
            if let Some(o) = opacity { out.push_str(&format!("frame-opacity = {:.2};\n", o as f64 / 100.0)); continue; }
        }
        out.push_str(line);
        out.push('\n');
    }
    if let Some(r) = radius {
        if !has_radius { out = format!("corner-radius = {};\n{}", r, out); }
    }
    if let Some(o) = opacity {
        if !has_inactive { out.push_str(&format!("inactive-opacity = {:.2};\n", o as f64 / 100.0)); }
        if !has_frame { out.push_str(&format!("frame-opacity = {:.2};\n", o as f64 / 100.0)); }
    }
    let _ = fs::write(&user_cfg, &out);
    let _ = fs::write(cfg_path("picom.conf"), &out);
    // Restart picom only if it is running: it reads the config at start-up.
    let running = !sh("pgrep -x picom 2>/dev/null").trim().is_empty();
    if running {
        let _ = sh("pkill -x picom 2>/dev/null; sleep 0.25; nohup picom --config \"$HOME/.config/picom.conf\" >/tmp/picom.log 2>&1 &");
    }
    running
}

fn cursor_current_size() -> i32 {
    let g = sh("gsettings get org.gnome.desktop.interface cursor-size 2>/dev/null").trim().to_string();
    let n = g.trim_matches(|c: char| !c.is_ascii_digit()).parse::<i32>().unwrap_or(-1);
    if matches!(n, 24 | 32 | 48) { return n; }
    read_cfg("cursor_size").parse::<i32>().unwrap_or(24)
}

// ------------------------- Backlight helpers -------------------------
fn brightness_get() -> Option<(f64, f64)> {
    if let Ok(o) = Command::new("brightnessctl").arg("max").output() {
        if o.status.success() {
            if let Ok(max) = String::from_utf8_lossy(&o.stdout).trim().parse::<f64>() {
                if max > 0.0 {
                    if let Ok(o2) = Command::new("brightnessctl").arg("get").output() {
                        if o2.status.success() {
                            if let Ok(cur) = String::from_utf8_lossy(&o2.stdout).trim().parse::<f64>() {
                                return Some((cur, max));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Ok(rd) = fs::read_dir("/sys/class/backlight") {
        for e in rd.flatten() {
            let p = e.path();
            let max = fs::read_to_string(p.join("max_brightness")).ok()?.trim().parse::<f64>().ok()?;
            let cur = fs::read_to_string(p.join("brightness")).ok()?.trim().parse::<f64>().ok()?;
            if max > 0.0 { return Some((cur, max)); }
        }
    }
    None
}

fn brightness_set(pct: u32) -> Result<String, String> {
    if Path::new("/usr/bin/brightnessctl").exists() || Path::new("/bin/brightnessctl").exists() || Path::new("/usr/local/bin/brightnessctl").exists() {
        let o = Command::new("brightnessctl").args(["set", &format!("{}%", pct)]).output();
        if let Ok(o) = o {
            if o.status.success() {
                return Ok(format!("Brightness: {}%", pct));
            }
            let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
            if !msg.is_empty() && !msg.contains("not found") {
                return Err(msg);
            }
        }
    }
    let mut ok = false;
    let mut last_err = String::from("backlight not found");
    if let Ok(rd) = fs::read_dir("/sys/class/backlight") {
        for e in rd.flatten() {
            let p = e.path();
            if let (Ok(maxs), Ok(_)) = (fs::read_to_string(p.join("max_brightness")), fs::read_to_string(p.join("brightness"))) {
                if let Ok(max) = maxs.trim().parse::<f64>() {
                    let val = ((max * pct as f64 / 100.0).round() as u64).max(1).min(max as u64);
                    match fs::write(p.join("brightness"), val.to_string()) {
                        Ok(_) => ok = true,
                        Err(e) => { last_err = format!("no access to {}: {}", p.join("brightness").display(), e); }
                    }
                }
            }
        }
    }
    if ok { Ok(format!("Brightness: {}%", pct)) } else { Err(last_err) }
}

// ------------------------- Keyboard / pointer helpers -------------------------
fn xkb_current() -> (String, String) {
    let q = sh("setxkbmap -query 2>/dev/null");
    let layout = q.lines().find_map(|l| l.strip_prefix("layout:")).map(|s| s.trim().to_string()).unwrap_or_default();
    let options = q.lines().find_map(|l| l.strip_prefix("options:")).map(|s| s.trim().to_string()).unwrap_or_default();
    (layout, options)
}

// Returns (device id, device name, accel speed, natural scrolling)
fn find_pointer() -> Option<(String, String, f64, bool)> {
    let list = sh("xinput list --short 2>/dev/null");
    for line in list.lines() {
        if !line.contains("pointer") || line.contains("XTEST") || line.contains("id=2 ") {
            continue;
        }
        let Some(idp) = line.split("id=").nth(1) else { continue };
        let id: String = idp.chars().take_while(|c| c.is_ascii_digit()).collect();
        if id.is_empty() { continue; }
        let props = sh(&format!("xinput list-props {} 2>/dev/null", id));
        let mut accel: Option<f64> = None;
        let mut nat: Option<bool> = None;
        for l in props.lines() {
            if l.contains("libinput Accel Speed") {
                if let Some(v) = l.split(':').nth(1) {
                    accel = v.trim().parse::<f64>().ok();
                }
            }
            if l.contains("libinput Natural Scrolling Enabled") {
                if let Some(v) = l.split(':').nth(1) {
                    nat = Some(v.trim() == "1");
                }
            }
        }
        if accel.is_some() || nat.is_some() {
            let name = line.split("id=").next().unwrap_or("").trim().to_string();
            return Some((id, name, accel.unwrap_or(0.0), nat.unwrap_or(false)));
        }
    }
    None
}

// ------------------------- Default apps helpers -------------------------
fn xdg_default(mime: &str) -> String {
    let s = sh(&format!("xdg-mime query default '{}' 2>/dev/null", mime)).trim().to_string();
    s.trim_end_matches(".desktop").to_string()
}

fn apply_mime_default(mime: &str, app: &str) -> Result<(), String> {
    if app.is_empty() || app == "Not set" {
        return Err("no application selected".to_string());
    }
    if !Path::new(&format!("/usr/share/applications/{}.desktop", app)).exists() {
        return Err(format!("{} is not installed", app));
    }
    let o = sh(&format!("xdg-mime default '{}.desktop' {} 2>&1", app, mime));
    if o.trim().is_empty() { Ok(()) } else { Err(o.trim().to_string()) }
}

fn set_combo_active(combo: &ComboBoxText, options: &[String], current: &str) {
    for o in options { combo.append_text(o); }
    let idx = options.iter().position(|o| o == current).unwrap_or(0);
    combo.set_active(Some(idx as u32));
}

fn clean_gpu_line(line: &str) -> String {
    // Keep only the device description after the PCI class, e.g.
    // "03:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Cezanne [Radeon Vega Series] [1002:1638] (rev c9)"
    let desc = match line.split_once("]: ") { Some((_, d)) => d, None => line };
    let mut s = desc.trim().to_string();
    if let Some(i) = s.find(" (rev ") { s.truncate(i); }
    for (from, to) in [
        ("Advanced Micro Devices, Inc. [AMD/ATI]", "AMD"),
        ("Advanced Micro Devices, Inc.", "AMD"),
        ("[AMD/ATI]", ""),
        ("Intel Corporation", "Intel"),
        ("NVIDIA Corporation", "NVIDIA"),
        ("Red Hat, Inc.", "Red Hat"),
    ] {
        s = s.replace(from, to);
    }
    // Drop PCI vendor:device hex codes like [1002:1638]; keep text in brackets.
    let mut out = String::new();
    let mut buf = String::new();
    let mut in_br = false;
    for c in s.chars() {
        if c == '[' {
            in_br = true;
            buf.clear();
        } else if c == ']' && in_br {
            in_br = false;
            let t = buf.trim();
            let is_hex = t.len() == 9
                && t.chars().nth(4) == Some(':')
                && t.chars().enumerate().all(|(i, ch)| i == 4 || ch.is_ascii_hexdigit());
            if !is_hex && !t.is_empty() { out.push('['); out.push_str(t); out.push(']'); }
        } else if in_br {
            buf.push(c);
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn glx_gpu() -> String {
    let out = sh("glxinfo -B 2>/dev/null");
    for line in out.lines() {
        if let Some(rest) = line.trim().strip_prefix("OpenGL renderer string:") {
            let name = rest.trim().split(" (").next().unwrap_or("").trim();
            if !name.is_empty() && !name.to_lowercase().contains("llvmpipe") && !name.to_lowercase().contains("softpipe") {
                return name.to_string();
            }
        }
        if let Some(rest) = line.trim().strip_prefix("Device:") {
            let name = rest.trim().split(" (").next().unwrap_or("").trim();
            if !name.is_empty() && !name.to_lowercase().contains("llvmpipe") && !name.to_lowercase().contains("softpipe") {
                return name.to_string();
            }
        }
    }
    String::new()
}

fn detect_gpu() -> String {
    let lspci = sh("lspci -nn 2>/dev/null | grep -E 'VGA|3D|Display'");
    let mut cleaned: Vec<String> = Vec::new();
    for line in lspci.lines() {
        let c = clean_gpu_line(line);
        if !c.is_empty() && !cleaned.contains(&c) { cleaned.push(c); }
    }
    let glx = glx_gpu();
    // Prefer a readable marketing name from lspci; fall back to glxinfo when
    // lspci only has a generic code name or is unavailable.
    if let Some(first) = cleaned.first() {
        let low = first.to_lowercase();
        let generic = ["cezanne", "renoir", "lucienne", "barcelo", "picasso", "raven", "raphael", "rembrandt", "phoenix", "hawk point", "vga compatible controller", "3d controller", "display controller"]
            .iter().any(|k| low.contains(k))
            && !low.contains("radeon") && !low.contains("geforce") && !low.contains("arc");
        if !generic { return cleaned.join(" · "); }
        let is_apu = ["cezanne", "renoir", "lucienne", "barcelo"].iter().any(|k| low.contains(k));
        // Mesa reports a generic "AMD Radeon Graphics" for Ryzen APUs. The CPU
        // model identifies the exact Vega iGPU (e.g. Ryzen 7 5700U -> Vega 8).
        if is_apu && (glx.is_empty() || glx.eq_ignore_ascii_case("AMD Radeon Graphics")) {
            let cpu = sh("awk -F': ' '/^model name/{print $2; exit}' /proc/cpuinfo 2>/dev/null").to_lowercase();
            for (model, igpu) in [
                ("5700u", "AMD Radeon Vega 8"), ("5800u", "AMD Radeon Vega 8"),
                ("5500u", "AMD Radeon Vega 7"), ("5600u", "AMD Radeon Vega 7"),
                ("5300u", "AMD Radeon Vega 6"), ("4500u", "AMD Radeon Vega 6"),
                ("4700u", "AMD Radeon Vega 7"), ("4800u", "AMD Radeon Vega 8"),
            ] {
                if cpu.contains(model) { return igpu.to_string(); }
            }
            return if low.contains("vega") { "AMD Radeon Vega".to_string() } else if !glx.is_empty() { glx } else { cleaned.join(" · ") };
        }
        if !glx.is_empty() { return glx; }
        if is_apu || low.contains("vega") { return "AMD Radeon Vega".to_string(); }
        return cleaned.join(" · ");
    }
    if !glx.is_empty() { return glx; }
    let drm = sh("ls /sys/class/drm 2>/dev/null | grep -E '^card[0-9]+$' | tr '\\n' ' '").trim().to_string();
    if !drm.is_empty() { return drm; }
    "Not determined".into()
}

fn main() {
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.Settings").build();
    // Optional start page: volga-settings --page appearance|network|display|input|power|apps|time|about
    let start_page = {
        let args: Vec<String> = std::env::args().collect();
        let mut p = "appearance".to_string();
        let mut i = 1;
        while i < args.len() {
            if args[i] == "--page" || args[i] == "-p" {
                if let Some(v) = args.get(i + 1) { p = v.clone(); }
                i += 2;
                continue;
            }
            if let Some(v) = args[i].strip_prefix("--page=") { p = v.to_string(); }
            i += 1;
        }
        p
    };
    app.connect_activate(move |app| {
        let start_page = start_page.clone();
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        let window = ApplicationWindow::builder()
            .application(app)
            .title("VolgaOS Settings")
            .default_width(1140)
            .default_height(760)
            .decorated(false)
            .build();

        let root = GtkBox::new(Orientation::Horizontal, 0);

        // Sidebar
        let sidebar = GtkBox::new(Orientation::Vertical, 6);
        sidebar.set_width_request(320);
        sidebar.set_margin_top(10); sidebar.set_margin_bottom(10);
        sidebar.set_margin_start(8);
        let side_title = Label::new(Some("VolgaOS Settings"));
        side_title.add_css_class("section-title");
        side_title.set_halign(Align::Start);
        side_title.set_margin_start(6);
        sidebar.append(&side_title);
        let side_items = [
            "🎨  Appearance and Sura UI",
            "📶  Network and Bluetooth",
            "🔊  Display and Sound",
            "⌨  Keyboard and Mouse",
            "🔋  Power",
            "📦  Apps and Autostart",
            "🕒  Time and Language",
            "ℹ  About VolgaOS",
        ];
        let side_list = ListBox::new();
        side_list.add_css_class("navigation-sidebar");
        side_list.set_selection_mode(gtk4::SelectionMode::Single);
        for name in side_items {
            let r = ListBoxRow::new();
            let l = Label::new(Some(name));
            l.set_halign(Align::Start);
            l.set_margin_start(8); l.set_margin_top(7); l.set_margin_bottom(7);
            r.set_child(Some(&l));
            side_list.append(&r);
        }
        let sc_side = ScrolledWindow::new();
        sc_side.set_vexpand(true);
        sc_side.set_child(Some(&side_list));
        sidebar.append(&sc_side);
        root.append(&sidebar);

        let stack = Stack::new();
        stack.set_hexpand(true);
        stack.set_vexpand(true);
        stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
        root.append(&stack);

        // ================= 1. Appearance & Sura UI =================
        {
            let (outer, inner) = page("Appearance and Sura UI");
            section(&inner, "Theme and wallpapers");
            let c = card(&inner);
            let mode_combo = ComboBoxText::new();
            mode_combo.append_text("Dark");
            mode_combo.append_text("Light");
            let cur_theme = read_cfg("theme");
            mode_combo.set_active(Some(if cur_theme == "light" { 1 } else { 0 }));
            row(&c, "Theme (auto-switch wallpapers dark/light)", &mode_combo);
            let mode_status = status_label(&c);
            {
                let st = mode_status.clone();
                let initial = cur_theme == "light";
                let guard = Rc::new(RefCell::new(initial));
                mode_combo.connect_changed(move |combo| {
                    if let Some(t) = combo.active_text() {
                        let is_light = t == "Light";
                        if *guard.borrow() == is_light { return; }
                        *guard.borrow_mut() = is_light;
                        apply_theme(&t, None);
                        set_status(&st, &format!("Theme: {}. Wallpapers switched automatically.", t));
                    }
                });
            }

            // ---------- New Year theme toggle ----------
            let nyc = card(&inner);
            let ny_switch = Switch::new();
            let ny_path = PathBuf::from(home()).join(".config/sura-orbit/theme.json");
            let cur_ny = fs::read_to_string(&ny_path).unwrap_or_default();
            let ny_on = if cur_ny.contains("auto") || cur_ny.trim().is_empty() {
                // auto: enabled until 2027-02-01
                true
            } else {
                cur_ny.contains("\"new_year_theme\": true") || cur_ny.contains("\"new_year_theme\":true")
            };
            ny_switch.set_active(ny_on);
            row(&nyc, "New Year theme (snow and frost)", &ny_switch);
            let ny_status = status_label(&nyc);
            {
                let st = ny_status.clone();
                ny_switch.connect_state_set(move |_sw, state| {
                    let val = if state { "true" } else { "false" };
                    let _ = fs::create_dir_all(PathBuf::from(home()).join(".config/sura-orbit"));
                    let _ = fs::write(&ny_path, format!("{{\"new_year_theme\": {}}}\n", val));
                    set_status(&st, if state { "New Year theme enabled." } else { "New Year theme disabled." });
                    gtk4::glib::Propagation::Proceed
                });
            }

            let wc = card(&inner);
            let wl = Label::new(Some("Gallery of 20 vector 2K wallpapers · click to apply"));
            wl.set_halign(Align::Start);
            wl.add_css_class("muted");
            wc.append(&wl);
            let wstatus = status_label(&wc);
            let flow = FlowBox::new();
            flow.set_selection_mode(gtk4::SelectionMode::None);
            flow.set_homogeneous(true);
            flow.set_max_children_per_line(4);
            flow.set_row_spacing(6);
            flow.set_column_spacing(6);
            for (prefix, label) in [("dark", "Dark"), ("light", "Light")] {
                for i in 1..=10 {
                    let file = format!("{}-{:02}.png", prefix, i);
                    let full = format!("/usr/share/backgrounds/volga/{}", file);
                    let b = Button::new();
                    b.set_tooltip_text(Some(&format!("{} · {}", label, file)));
                    let vb = GtkBox::new(Orientation::Vertical, 2);
                    let pic = Picture::for_filename(&full);
                    pic.set_content_fit(gtk4::ContentFit::Cover);
                    pic.set_size_request(160, 86);
                    pic.set_can_shrink(true);
                    let l = Label::new(Some(&file));
                    l.add_css_class("muted");
                    l.set_text(&format!("{} · {}", label, file));
                    l.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
                    l.set_max_width_chars(22);
                    vb.append(&pic); vb.append(&l);
                    b.set_child(Some(&vb));
                    let file_c = file.clone();
                    let st = wstatus.clone();
                    b.connect_clicked(move |_| {
                        if apply_wallpaper(&file_c) {
                            set_status(&st, &format!("Wallpaper applied: {}", file_c));
                        } else {
                            set_status(&st, &format!("Wallpaper file not found: /usr/share/backgrounds/volga/{}", file_c));
                        }
                    });
                    flow.append(&b);
                }
            }
            wc.append(&flow);

            section(&inner, "Accent, rounding and transparency");
            let ac = card(&inner);
            let accent_row = GtkBox::new(Orientation::Horizontal, 6);
            let al = Label::new(Some("Accent color"));
            al.set_hexpand(true);
            al.set_halign(Align::Start);
            accent_row.append(&al);
            let ast = status_label(&ac);
            let cur_accent = read_cfg("accent");
            let accents = ["#5882FA", "#22C55E", "#F59E0B", "#EF4444", "#A855F7", "#06B6D4", "#F472B6"];
            let mut accent_btns: Vec<(String, Button)> = Vec::new();
            for hex in accents {
                let b = Button::with_label(hex);
                if cur_accent.eq_ignore_ascii_case(hex) { b.add_css_class("suggested-action"); }
                accent_btns.push((hex.to_string(), b.clone()));
                accent_row.append(&b);
            }
            for (hex_c, b) in &accent_btns {
                let hex_c = hex_c.clone();
                let st = ast.clone();
                let all = accent_btns.clone();
                b.connect_clicked(move |_| {
                    write_cfg("accent", &hex_c);
                    for (h, btn) in &all {
                        if *h == hex_c { btn.add_css_class("suggested-action"); } else { btn.remove_css_class("suggested-action"); }
                    }
                    set_status(&st, &format!("Accent: {}. Sura UI will apply the color within a second.", hex_c));
                });
            }
            ac.append(&accent_row);
            let cur_radius = read_cfg("radius").parse::<i32>().unwrap_or(14);
            let radius_spin = SpinButton::with_range(0.0, 24.0, 1.0);
            radius_spin.set_value(cur_radius as f64);
            row(&ac, "Window corner radius (px)", &radius_spin);
            let cur_op = read_cfg("opacity").parse::<i32>().unwrap_or(92);
            let op_spin = SpinButton::with_range(50.0, 100.0, 1.0);
            op_spin.set_value(cur_op as f64);
            row(&ac, "Background opacity of windows and panels (%)", &op_spin);
            let apply_win = Button::with_label("Apply rounding and transparency");
            apply_win.add_css_class("suggested-action");
            let ast2 = ast.clone();
            {
                let r = radius_spin.clone();
                let o = op_spin.clone();
                let st = ast2.clone();
                apply_win.connect_clicked(move |_| {
                    let rv = r.value() as i32;
                    let ov = o.value() as i32;
                    write_cfg("radius", &rv.to_string());
                    write_cfg("opacity", &ov.to_string());
                    let restarted = update_picom_config(Some(rv), Some(ov));
                    set_status(&st, &format!(
                        "Applied: radius {} px, opacity {}% ({}).",
                        rv, ov,
                        if restarted { "picom restarted" } else { "config saved, picom is not running now" }
                    ));
                });
            }
            ac.append(&apply_win);

            let cc = card(&inner);
            let cursor_combo = ComboBoxText::new();
            for s in ["24", "32", "48"] { cursor_combo.append_text(s); }
            let cur_size = cursor_current_size();
            cursor_combo.set_active(Some(match cur_size { 32 => 1, 48 => 2, _ => 0 }));
            row(&cc, "Sura Cursor size (px)", &cursor_combo);
            let cursor_status = status_label(&cc);
            {
                let st = cursor_status.clone();
                let initial = cur_size.to_string();
                let guard = Rc::new(RefCell::new(initial));
                cursor_combo.connect_changed(move |c| {
                    if let Some(t) = c.active_text() {
                        let t = t.to_string();
                        if *guard.borrow() == t { return; }
                        *guard.borrow_mut() = t.clone();
                        write_cfg("cursor_size", &t);
                        let _ = sh(&format!(
                            "gsettings set org.gnome.desktop.interface cursor-theme 'Sura-Cursor' 2>/dev/null; \
                             gsettings set org.gnome.desktop.interface cursor-size {} 2>/dev/null; \
                             printf 'Xcursor.theme: Sura-Cursor\\nXcursor.size: {}\\n' | xrdb -merge 2>/dev/null || true",
                            t, t
                        ));
                        set_status(&st, &format!("Cursor: Sura-Cursor {} px (applies to new windows).", t));
                    }
                });
            }

            stack.add_titled(&outer, Some("appearance"), "Appearance and Sura UI");
        }

        // ================= 2. Network & Bluetooth =================
        {
            let (outer, inner) = page("Network and Bluetooth");
            section(&inner, "Wi-Fi");
            let wc = card(&inner);
            let wifi_switch = Switch::new();
            wifi_switch.set_active(sh("nmcli radio wifi 2>/dev/null").trim() == "enabled");
            row(&wc, "Wi-Fi adapter", &wifi_switch);
            let net_status = status_label(&wc);
            {
                let st = net_status.clone();
                wifi_switch.connect_state_set(move |_, active| {
                    let o = sh(if active { "nmcli radio wifi on 2>&1" } else { "nmcli radio wifi off 2>&1" });
                    set_status(&st, &if o.trim().is_empty() {
                        format!("Wi-Fi: {}", if active { "on" } else { "off" })
                    } else { o.trim().to_string() });
                    gtk4::glib::Propagation::Proceed
                });
            }
            let scan_btn = Button::with_label("Scan networks");
            let net_list = ListBox::new();
            net_list.set_selection_mode(gtk4::SelectionMode::Single);
            let scan_status = status_label(&wc);
            {
                let nl = net_list.clone();
                let st = scan_status.clone();
                scan_btn.connect_clicked(move |_| {
                    while let Some(c) = nl.first_child() { nl.remove(&c); }
                    let out = sh("nmcli -t -f SSID,SECURITY,SIGNAL dev wifi list --rescan yes 2>/dev/null");
                    let mut n = 0;
                    for line in out.lines() {
                        let parts: Vec<&str> = line.split(':').collect();
                        let ssid = parts.get(0).copied().unwrap_or("").trim();
                        if ssid.is_empty() { continue; }
                        let sec = parts.get(1).copied().unwrap_or("");
                        let sig = parts.get(2).copied().unwrap_or("");
                        let r = ListBoxRow::new();
                        let l = Label::new(Some(&format!("{}   {}   {}%", ssid, if sec.is_empty() { "open" } else { sec }, sig)));
                        l.set_halign(Align::Start);
                        l.set_margin_start(8); l.set_margin_top(4); l.set_margin_bottom(4);
                        r.set_child(Some(&l));
                        r.set_widget_name(&format!("{}\u{1f}{}", ssid, sec));
                        nl.append(&r);
                        n += 1;
                    }
                    set_status(&st, &format!("Networks found: {}", n));
                });
            }
            wc.append(&scan_btn);
            let net_scroll = ScrolledWindow::new();
            net_scroll.set_min_content_height(130);
            net_scroll.set_child(Some(&net_list));
            wc.append(&net_scroll);
            let pw_entry = Entry::new();
            pw_entry.set_placeholder_text(Some("Wi-Fi password (for secured network)"));
            wc.append(&pw_entry);
            let connect_btn = Button::with_label("Connect to selected network");
            connect_btn.add_css_class("suggested-action");
            {
                let nl = net_list.clone();
                let pw = pw_entry.clone();
                let st = scan_status.clone();
                connect_btn.connect_clicked(move |_| {
                    let Some(row) = nl.selected_row() else { set_status(&st, "Select a network in the list"); return };
                    let raw = row.widget_name().to_string();
                    let ssid = raw.split('\u{1f}').next().unwrap_or("").to_string();
                    let password = pw.text().to_string();
                    let cmd = if password.is_empty() {
                        format!("nmcli dev wifi connect '{}' 2>&1", ssid.replace('\'', "'\\''"))
                    } else {
                        format!("nmcli dev wifi connect '{}' password '{}' 2>&1", ssid.replace('\'', "'\\''"), password.replace('\'', "'\\''"))
                    };
                    let out = sh(&cmd);
                    set_status(&st, &if out.trim().is_empty() { format!("Connected to {}", ssid) } else { out.trim().to_string() });
                });
            }
            wc.append(&connect_btn);

            section(&inner, "Wired network");
            let ec = card(&inner);
            let eth_lbl = Label::new(Some(""));
            eth_lbl.set_halign(Align::Start);
            eth_lbl.set_wrap(true);
            {
                let txt = sh("nmcli -t -f DEVICE,TYPE,STATE dev status 2>/dev/null | grep -E 'ethernet|802-3' || echo 'Ethernet not found'");
                eth_lbl.set_text(txt.trim());
            }
            ec.append(&eth_lbl);
            let eth_btn = Button::with_label("Refresh Ethernet status");
            {
                let l = eth_lbl.clone();
                eth_btn.connect_clicked(move |_| {
                    let txt = sh("nmcli -t -f DEVICE,TYPE,STATE dev status 2>/dev/null | grep -E 'ethernet|802-3' || echo 'Ethernet not found'");
                    l.set_text(txt.trim());
                });
            }
            ec.append(&eth_btn);

            section(&inner, "Bluetooth");
            let bc = card(&inner);
            let bt_switch = Switch::new();
            bt_switch.set_active(sh("bluetoothctl show 2>/dev/null | grep -q 'Powered: yes' && echo yes").trim() == "yes");
            row(&bc, "Bluetooth adapter", &bt_switch);
            let bt_status = status_label(&bc);
            {
                let st = bt_status.clone();
                bt_switch.connect_state_set(move |_, active| {
                    let o = sh(if active { "bluetoothctl power on 2>&1" } else { "bluetoothctl power off 2>&1" });
                    set_status(&st, &if o.trim().is_empty() {
                        format!("Bluetooth: {}", if active { "on" } else { "off" })
                    } else { o.trim().to_string() });
                    gtk4::glib::Propagation::Proceed
                });
            }
            let bt_scan = Button::with_label("Search Bluetooth devices");
            let bt_list = ListBox::new();
            bt_list.set_selection_mode(gtk4::SelectionMode::Single);
            {
                let bl = bt_list.clone();
                let st = bt_status.clone();
                bt_scan.connect_clicked(move |_| {
                    while let Some(c) = bl.first_child() { bl.remove(&c); }
                    let out = sh("timeout 7 bluetoothctl --timeout 6 scan on >/dev/null 2>&1; bluetoothctl devices 2>/dev/null");
                    let mut n = 0;
                    for line in out.lines() {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if parts.len() >= 3 && parts[0] == "Device" {
                            let mac = parts[1];
                            let name = parts[2..].join(" ");
                            let r = ListBoxRow::new();
                            let l = Label::new(Some(&format!("{}  {}", name, mac)));
                            l.set_halign(Align::Start);
                            l.set_margin_start(8); l.set_margin_top(4); l.set_margin_bottom(4);
                            r.set_child(Some(&l));
                            r.set_widget_name(mac);
                            bl.append(&r);
                            n += 1;
                        }
                    }
                    set_status(&st, &format!("Devices found: {}", n));
                });
            }
            bc.append(&bt_scan);
            let bts = ScrolledWindow::new();
            bts.set_min_content_height(110);
            bts.set_child(Some(&bt_list));
            bc.append(&bts);
            let bt_conn = Button::with_label("Connect to selected device");
            {
                let bl = bt_list.clone();
                let st = bt_status.clone();
                bt_conn.connect_clicked(move |_| {
                    if let Some(row) = bl.selected_row() {
                        let mac = row.widget_name().to_string();
                        let out = sh(&format!("bluetoothctl connect {} 2>&1", mac));
                        set_status(&st, &if out.trim().is_empty() { format!("Connected to {}", mac) } else { out.trim().to_string() });
                    } else { set_status(&st, "Select a device"); }
                });
            }
            bc.append(&bt_conn);
            stack.add_titled(&outer, Some("network"), "Network and Bluetooth");
        }

        // ================= 3. Display & Sound =================
        {
            let (outer, inner) = page("Display and Sound");
            section(&inner, "Display (xrandr)");
            let dc = card(&inner);
            // Parse xrandr: connected outputs with their modes and current mode.
            let xr = sh("xrandr --query 2>/dev/null");
            let mut outputs: Vec<(String, Vec<String>, String)> = Vec::new();
            let mut cur_out: Option<usize> = None;
            for line in xr.lines() {
                if !line.starts_with(' ') && !line.starts_with('\t') {
                    let p: Vec<&str> = line.split_whitespace().collect();
                    if p.len() >= 2 && p[1] == "connected" {
                        outputs.push((p[0].to_string(), Vec::new(), String::new()));
                        cur_out = Some(outputs.len() - 1);
                    } else {
                        cur_out = None;
                    }
                } else if let Some(oi) = cur_out {
                    let toks: Vec<&str> = line.split_whitespace().collect();
                    if let Some(m) = toks.first() {
                        let is_mode = m.contains('x')
                            && m.chars().all(|c| c.is_ascii_digit() || c == 'x' || c == '.')
                            && m.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
                        if is_mode {
                            if !outputs[oi].1.contains(&m.to_string()) {
                                outputs[oi].1.push(m.to_string());
                            }
                            if line.contains('*') {
                                outputs[oi].2 = m.to_string();
                            }
                        }
                    }
                }
            }
            let outputs = Rc::new(RefCell::new(outputs));
            let output_combo = ComboBoxText::new();
            let mode_combo = ComboBoxText::new();
            let out_names: Vec<String> = outputs.borrow().iter().map(|o| o.0.clone()).collect();
            for n in &out_names { output_combo.append_text(n); }
            let rebuild_modes = {
                let outputs = outputs.clone();
                let mode_combo = mode_combo.clone();
                move |oi: usize| {
                    mode_combo.remove_all();
                    let outs = outputs.borrow();
                    let Some(o) = outs.get(oi) else { return };
                    if o.1.is_empty() { mode_combo.append_text("no modes"); mode_combo.set_active(Some(0)); return; }
                    for m in &o.1 { mode_combo.append_text(m); }
                    let idx = o.1.iter().position(|m| *m == o.2).unwrap_or(0);
                    mode_combo.set_active(Some(idx as u32));
                }
            };
            if out_names.is_empty() {
                output_combo.append_text("no connected outputs");
                mode_combo.append_text("—");
                output_combo.set_active(Some(0));
                mode_combo.set_active(Some(0));
            } else {
                output_combo.set_active(Some(0));
                rebuild_modes(0);
            }
            {
                let rb = rebuild_modes.clone();
                output_combo.connect_changed(move |c| {
                    if let Some(i) = c.active() {
                        rb(i as usize);
                    }
                });
            }
            if out_names.len() > 1 {
                row(&dc, "Display output", &output_combo);
            } else {
                row(&dc, &format!("Display ({})", out_names.first().map(|s| s.as_str()).unwrap_or("not found")), &output_combo);
            }
            row(&dc, "Resolution (mode)", &mode_combo);
            let disp_status = status_label(&dc);
            let disp_btn = Button::with_label("Apply resolution");
            {
                let oc = output_combo.clone();
                let mc = mode_combo.clone();
                let outs = outputs.clone();
                let st = disp_status.clone();
                disp_btn.connect_clicked(move |_| {
                    let Some(oi) = oc.active() else { return };
                    let Some(m) = mc.active_text() else { return };
                    let Some(name) = outputs.borrow().get(oi as usize).map(|o| o.0.clone()) else {
                        set_status(&st, "No connected xrandr output found");
                        return;
                    };
                    let o = sh(&format!("xrandr --output '{}' --mode '{}' 2>&1", name, m));
                    write_cfg("resolution", &format!("{} {}", name, m));
                    set_status(&st, &if o.trim().is_empty() { format!("Applied: {} {}", name, m) } else { o.trim().to_string() });
                });
            }
            dc.append(&disp_btn);

            let sc = card(&inner);
            let scale_combo = ComboBoxText::new();
            let scale_vals = [100.0f64, 125.0, 150.0, 175.0, 200.0];
            for v in scale_vals { scale_combo.append_text(&format!("{:.0}%", v)); }
            let scale_cur = sh("gsettings get org.gnome.desktop.interface text-scaling-factor 2>/dev/null").trim().to_string();
            let pct_now = scale_cur.trim_matches(|c: char| !c.is_ascii_digit() && c != '.').parse::<f64>().unwrap_or(1.0) * 100.0;
            let sidx = scale_vals.iter().position(|v| (v - pct_now).abs() < 3.0).unwrap_or(0);
            scale_combo.set_active(Some(sidx as u32));
            row(&sc, "UI scale (Xft.dpi + text-scaling-factor)", &scale_combo);
            let scale_status = status_label(&sc);
            let scale_btn = Button::with_label("Apply scale");
            {
                let combo = scale_combo.clone();
                let st = scale_status.clone();
                scale_btn.connect_clicked(move |_| {
                    let Some(t) = combo.active_text() else { return };
                    let pct = t.trim_end_matches('%').parse::<f64>().unwrap_or(100.0);
                    let factor = pct / 100.0;
                    let dpi = (96.0 * factor).round() as u32;
                    write_cfg("scale", &format!("{:.0}", pct));
                    let o = sh(&format!(
                        "gsettings set org.gnome.desktop.interface text-scaling-factor {:.2} 2>&1; printf 'Xft.dpi: {}\\n' | xrdb -merge 2>&1",
                        factor, dpi
                    ));
                    set_status(&st, &if o.trim().is_empty() {
                        format!("Scale: {:.0}% (Xft.dpi = {}) — applies to new windows and panels.", pct, dpi)
                    } else { o.trim().to_string() });
                });
            }
            sc.append(&scale_btn);

            let bc = card(&inner);
            let brightness = SpinButton::with_range(0.0, 100.0, 1.0);
            let bright_cur = brightness_get().map(|(c, m)| (c / m * 100.0).clamp(0.0, 100.0)).unwrap_or(70.0);
            brightness.set_value(bright_cur);
            let bat_text = if brightness_get().is_some() { format!("Screen brightness ({:.0}%)", bright_cur) } else { "Screen brightness (%) — backlight not found".to_string() };
            row(&bc, &bat_text, &brightness);
            let bright_btn = Button::with_label("Apply brightness");
            let bst = status_label(&bc);
            {
                let b = brightness.clone();
                let st = bst.clone();
                bright_btn.connect_clicked(move |_| {
                    let v = b.value() as u32;
                    match brightness_set(v) {
                        Ok(msg) => set_status(&st, &msg),
                        Err(e) => set_status(&st, &format!("Failed to change brightness: {}", e)),
                    }
                });
            }
            bc.append(&bright_btn);

            section(&inner, "Sound (pactl)");
            let ac = card(&inner);
            let sink_combo = ComboBoxText::new();
            let sinks = sh("pactl list short sinks 2>/dev/null");
            let mut sink_names: Vec<String> = Vec::new();
            for line in sinks.lines() {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() >= 2 && !sink_names.contains(&p[1].to_string()) {
                    sink_combo.append_text(p[1]);
                    sink_names.push(p[1].to_string());
                }
            }
            let cur_sink = sh("pactl get-default-sink 2>/dev/null").trim().to_string();
            if sink_names.is_empty() {
                sink_combo.append_text("default");
                sink_names.push("default".to_string());
            } else if !cur_sink.is_empty() && !sink_names.contains(&cur_sink) {
                sink_combo.prepend_text(&cur_sink);
                sink_names.insert(0, cur_sink.clone());
            }
            if let Some(i) = sink_names.iter().position(|s| *s == cur_sink) {
                sink_combo.set_active(Some(i as u32));
            } else {
                sink_combo.set_active(Some(0));
            }
            row(&ac, "Audio output (playback device)", &sink_combo);
            let apply_sink = Button::with_label("Select audio output");
            let ast = status_label(&ac);
            {
                let sc_c = sink_combo.clone();
                let st = ast.clone();
                apply_sink.connect_clicked(move |_| {
                    if let Some(name) = sc_c.active_text() {
                        let o = sh(&format!("pactl set-default-sink '{}' 2>&1", name));
                        set_status(&st, &if o.trim().is_empty() { format!("Output: {}", name) } else { o.trim().to_string() });
                    }
                });
            }
            ac.append(&apply_sink);

            let sink_mute = Switch::new();
            sink_mute.set_active(sh("pactl get-sink-mute @DEFAULT_SINK@ 2>/dev/null").contains("yes"));
            row(&ac, "Mute sound output", &sink_mute);
            let sm_st = status_label(&ac);
            {
                let st = sm_st.clone();
                sink_mute.connect_state_set(move |_, active| {
                    let o = sh(&format!("pactl set-sink-mute @DEFAULT_SINK@ {} 2>&1", if active { 1 } else { 0 }));
                    set_status(&st, &if o.trim().is_empty() {
                        format!("Sound output: {}", if active { "off" } else { "on" })
                    } else { o.trim().to_string() });
                    gtk4::glib::Propagation::Proceed
                });
            }

            let vol_scale = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0);
            vol_scale.set_value(70.0);
            vol_scale.set_hexpand(true);
            if let Some(p) = sh("pactl get-sink-volume @DEFAULT_SINK@ 2>/dev/null").split('%').next()
                .and_then(|s| s.split_whitespace().last()).and_then(|n| n.parse::<f64>().ok()) {
                vol_scale.set_value(p.clamp(0.0, 100.0));
            }
            row(&ac, "Output volume", &vol_scale);
            let vol_btn = Button::with_label("Apply output volume");
            let vst = status_label(&ac);
            {
                let s = vol_scale.clone();
                let st = vst.clone();
                vol_btn.connect_clicked(move |_| {
                    let v = s.value() as u32;
                    let o = sh(&format!("pactl set-sink-volume @DEFAULT_SINK@ {}% 2>&1", v));
                    set_status(&st, &if o.trim().is_empty() { format!("Output volume: {}%", v) } else { o.trim().to_string() });
                });
            }
            ac.append(&vol_btn);

            let source_mute = Switch::new();
            source_mute.set_active(sh("pactl get-source-mute @DEFAULT_SOURCE@ 2>/dev/null").contains("yes"));
            row(&ac, "Mute microphone", &source_mute);
            let srcm_st = status_label(&ac);
            {
                let st = srcm_st.clone();
                source_mute.connect_state_set(move |_, active| {
                    let o = sh(&format!("pactl set-source-mute @DEFAULT_SOURCE@ {} 2>&1", if active { 1 } else { 0 }));
                    set_status(&st, &if o.trim().is_empty() {
                        format!("Microphone: {}", if active { "off" } else { "on" })
                    } else { o.trim().to_string() });
                    gtk4::glib::Propagation::Proceed
                });
            }

            let mic_scale = Scale::with_range(Orientation::Horizontal, 0.0, 100.0, 1.0);
            mic_scale.set_value(80.0);
            mic_scale.set_hexpand(true);
            if let Some(p) = sh("pactl get-source-volume @DEFAULT_SOURCE@ 2>/dev/null").split('%').next()
                .and_then(|s| s.split_whitespace().last()).and_then(|n| n.parse::<f64>().ok()) {
                mic_scale.set_value(p.clamp(0.0, 100.0));
            }
            row(&ac, "Microphone volume", &mic_scale);
            let mic_btn = Button::with_label("Apply microphone volume");
            let mst = status_label(&ac);
            {
                let s = mic_scale.clone();
                let st = mst.clone();
                mic_btn.connect_clicked(move |_| {
                    let v = s.value() as u32;
                    let o = sh(&format!("pactl set-source-volume @DEFAULT_SOURCE@ {}% 2>&1", v));
                    set_status(&st, &if o.trim().is_empty() { format!("Microphone: {}%", v) } else { o.trim().to_string() });
                });
            }
            ac.append(&mic_btn);

            let bal_scale = Scale::with_range(Orientation::Horizontal, -100.0, 100.0, 5.0);
            bal_scale.set_value(0.0);
            bal_scale.set_hexpand(true);
            row(&ac, "Balance Left ↔ Right", &bal_scale);
            let bal_btn = Button::with_label("Apply balance");
            let blst = status_label(&ac);
            {
                let s = bal_scale.clone();
                let st = blst.clone();
                bal_btn.connect_clicked(move |_| {
                    let bal = s.value();
                    let left = ((100.0 + bal) / 200.0).clamp(0.0, 1.0);
                    let right = 1.0 - left;
                    let o = sh(&format!("pactl set-sink-balance @DEFAULT_SINK@ {:.2}:{:.2} 2>&1", left, right));
                    set_status(&st, &if o.trim().is_empty() { format!("Balance: L {:.0}% / R {:.0}%", left * 100.0, right * 100.0) } else { o.trim().to_string() });
                });
            }
            ac.append(&bal_btn);

            stack.add_titled(&outer, Some("display"), "Display and Sound");
        }

        // ================= 4. Keyboard & Mouse =================
        {
            let (outer, inner) = page("Keyboard and Mouse");
            section(&inner, "Keyboard");
            let kc = card(&inner);
            let (cur_layout, cur_options) = xkb_current();
            let mut layouts: Vec<String> = ["us,ru", "ru,us", "us", "ru", "de", "fr"]
                .iter().map(|s| s.to_string()).collect();
            if !cur_layout.is_empty() && !layouts.contains(&cur_layout) {
                layouts.push(cur_layout.clone());
            }
            let layout_combo = ComboBoxText::new();
            for l in &layouts { layout_combo.append_text(l); }
            let lidx = layouts.iter().position(|s| *s == cur_layout).unwrap_or(0);
            layout_combo.set_active(Some(lidx as u32));
            row(&kc, "Layouts (RU / EN)", &layout_combo);
            let switch_combo = ComboBoxText::new();
            let switch_opts = [
                ("Alt+Shift", "grp:alt_shift_toggle"),
                ("Super+Space", "grp:win_space_toggle"),
                ("Ctrl+Shift", "grp:ctrl_shift_toggle"),
            ];
            for (n, _) in switch_opts { switch_combo.append_text(n); }
            let mut sw_idx = 0usize;
            for (i, (_, opt)) in switch_opts.iter().enumerate() {
                if cur_options.contains(opt) { sw_idx = i; }
            }
            switch_combo.set_active(Some(sw_idx as u32));
            row(&kc, "Layout switching", &switch_combo);

            let xsetq = sh("xset q 2>/dev/null");
            let parse_after = |key: &str| -> Option<f64> {
                for line in xsetq.lines() {
                    if let Some(pos) = line.find(key) {
                        if let Some(tok) = line[pos + key.len()..].split_whitespace().next() {
                            if let Ok(v) = tok.parse::<f64>() { return Some(v); }
                        }
                    }
                }
                None
            };
            let delay = SpinButton::with_range(100.0, 1000.0, 25.0);
            delay.set_value(parse_after("delay:").unwrap_or(660.0));
            row(&kc, "Repeat delay (ms)", &delay);
            let rate = SpinButton::with_range(1.0, 50.0, 1.0);
            rate.set_value(parse_after("rate:").unwrap_or(25.0));
            row(&kc, "Repeat rate (Hz)", &rate);
            let kstatus = status_label(&kc);
            let kapply = Button::with_label("Apply keyboard settings");
            kapply.add_css_class("suggested-action");
            {
                let lc = layout_combo.clone();
                let sc = switch_combo.clone();
                let d = delay.clone();
                let r = rate.clone();
                let st = kstatus.clone();
                let sw_opts_c: Vec<(String, String)> = switch_opts.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                kapply.connect_clicked(move |_| {
                    let layout = lc.active_text().map(|s| s.to_string()).unwrap_or_else(|| "us,ru".into());
                    let sw_name = sc.active_text().map(|s| s.to_string()).unwrap_or_default();
                    let opt = sw_opts_c.iter().find(|(n, _)| *n == sw_name).map(|(_, o)| o.clone())
                        .unwrap_or_else(|| "grp:alt_shift_toggle".to_string());
                    let o1 = sh(&format!("setxkbmap -layout '{}' -option '{}' 2>&1", layout, opt));
                    let o2 = sh(&format!("xset r rate {} {} 2>&1", d.value() as u32, r.value() as u32));
                    write_cfg("keyboard_layouts", &layout);
                    write_cfg("keyboard_switch", &opt);
                    let errs: Vec<String> = [o1.trim(), o2.trim()].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
                    let tail = if errs.is_empty() { "— applied".to_string() } else { format!("— {}", errs.join("; ")) };
                    set_status(&st, &format!("Layouts: {} ({}) · repeat {} ms / {} Hz {}", layout, opt, d.value() as u32, r.value() as u32, tail));
                });
            }
            kc.append(&kapply);

            section(&inner, "Mouse and pointer");
            let mc = card(&inner);
            let ptr = find_pointer();
            let speed = Scale::with_range(Orientation::Horizontal, -1.0, 1.0, 0.05);
            speed.set_value(ptr.as_ref().map(|p| p.2).unwrap_or(0.0).clamp(-1.0, 1.0));
            speed.set_hexpand(true);
            row(&mc, "Pointer speed (-1 … +1)", &speed);
            let natural = Switch::new();
            natural.set_active(ptr.as_ref().map(|p| p.3).unwrap_or(false));
            row(&mc, "Natural scrolling", &natural);
            let ptr_name = ptr.as_ref().map(|p| p.1.clone()).unwrap_or_else(|| "libinput device not found".to_string());
            let mstatus = status_label(&mc);
            set_status(&mstatus, &format!("Pointer: {}", ptr_name));
            let mapply = Button::with_label("Apply mouse settings");
            mapply.add_css_class("suggested-action");
            {
                let sp = speed.clone();
                let nat = natural.clone();
                let st = mstatus.clone();
                mapply.connect_clicked(move |_| {
                    let v = sp.value();
                    let n = if nat.is_active() { "1" } else { "0" };
                    let Some((id, name, _, _)) = find_pointer() else {
                        set_status(&st, "Pointer with libinput support (xinput) not found");
                        return;
                    };
                    let o1 = sh(&format!("xinput --set-prop {} 'libinput Accel Speed' {:.2} 2>&1", id, v));
                    let o2 = sh(&format!("xinput --set-prop {} 'libinput Natural Scrolling Enabled' {} 2>&1", id, n));
                    write_cfg("mouse_speed", &format!("{:.2}", v));
                    write_cfg("mouse_natural", n);
                    let errs: Vec<String> = [o1.trim(), o2.trim()].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
                    let msg = if errs.is_empty() {
                        format!("{} (id {}): speed {:.2}, natural scrolling {}", name, id, v, if nat.is_active() { "on" } else { "off" })
                    } else { errs.join("; ") };
                    set_status(&st, &msg);
                });
            }
            mc.append(&mapply);
            stack.add_titled(&outer, Some("input"), "Keyboard and Mouse");
        }

        // ================= 5. Power =================
        {
            let (outer, inner) = page("Power");
            section(&inner, "Battery");
            let bc = card(&inner);
            let bat_lbl = Label::new(Some("Battery: reading..."));
            bat_lbl.set_halign(Align::Start);
            bc.append(&bat_lbl);
            let read_bat = || -> String {
                let cap = sh("cat /sys/class/power_supply/BAT*/capacity 2>/dev/null | head -1").trim().to_string();
                let stat = sh("cat /sys/class/power_supply/BAT*/status 2>/dev/null | head -1").trim().to_string();
                if cap.is_empty() { "Battery: not found (running on AC)".to_string() }
                else { format!("Battery: {}% · {}", cap, stat) }
            };
            bat_lbl.set_text(&read_bat());
            let bat_btn = Button::with_label("Refresh battery level");
            {
                let l = bat_lbl.clone();
                bat_btn.connect_clicked(move |_| l.set_text(&read_bat()));
            }
            bc.append(&bat_btn);

            section(&inner, "Performance and screen timers");
            let pc = card(&inner);
            let perf = ComboBoxText::new();
            for p in ["Power saver", "Balanced", "Performance"] { perf.append_text(p); }
            let cur_prof = sh("powerprofilesctl get 2>/dev/null").trim().to_string();
            let pidx = match cur_prof.as_str() {
                "power-saver" => 0,
                "performance" => 2,
                _ => cfg_val("power_profile").map(|c| match c.as_str() { "power-saver" => 0, "performance" => 2, _ => 1 }).unwrap_or(1),
            };
            perf.set_active(Some(pidx));
            row(&pc, "Performance profile", &perf);

            let timers = ComboBoxText::new();
            let timer_opts = [("1 min", 60u32), ("5 min", 300), ("10 min", 600), ("30 min", 1800), ("Never", 0)];
            for (n, _) in timer_opts { timers.append_text(n); }
            let cur_timeout: u32 = cfg_val("screen_timeout").and_then(|s| s.parse::<u32>().ok())
                .or_else(|| {
                    let q = sh("xset q 2>/dev/null");
                    for line in q.lines() {
                        if let Some(pos) = line.find("timeout:") {
                            if let Some(tok) = line[pos + 8..].split_whitespace().next() {
                                if let Ok(v) = tok.parse::<u32>() { return Some(v); }
                            }
                        }
                    }
                    None
                }).unwrap_or(600);
            let tidx = timer_opts.iter().position(|(_, s)| *s == cur_timeout).unwrap_or(2);
            timers.set_active(Some(tidx as u32));
            row(&pc, "Screen blanking", &timers);
            let pstatus = status_label(&pc);
            let papply = Button::with_label("Apply power settings");
            papply.add_css_class("suggested-action");
            {
                let pf = perf.clone();
                let tm = timers.clone();
                let st = pstatus.clone();
                let timer_list: Vec<(String, u32)> = timer_opts.iter().map(|(a, b)| (a.to_string(), *b)).collect();
                papply.connect_clicked(move |_| {
                    let prof = match pf.active_text().map(|s| s.to_string()).unwrap_or_default().as_str() {
                        "Power saver" => "power-saver",
                        "Performance" => "performance",
                        _ => "balanced",
                    };
                    let o1 = sh(&format!("powerprofilesctl set {} 2>&1", prof));
                    let tname = tm.active_text().map(|s| s.to_string()).unwrap_or_default();
                    let secs = timer_list.iter().find(|(n, _)| *n == tname).map(|(_, s)| *s).unwrap_or(600);
                    let o2 = if secs == 0 {
                        sh("xset s off; xset -dpms 2>&1")
                    } else {
                        sh(&format!("xset s {0} {0}; xset dpms {0} {0} {0} 2>&1", secs))
                    };
                    write_cfg("power_profile", prof);
                    write_cfg("screen_timer", &tname);
                    write_cfg("screen_timeout", &secs.to_string());
                    let errs: Vec<String> = [o1.trim(), o2.trim()].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
                    let tail = if errs.is_empty() { String::new() } else { format!(" · {}", errs.join("; ")) };
                    set_status(&st, &format!("Profile: {} · screen: {}{}", prof, tname, tail));
                });
            }
            pc.append(&papply);
            stack.add_titled(&outer, Some("power"), "Power");
        }

        // ================= 6. Default apps & autostart =================
        {
            let (outer, inner) = page("Default Apps and Autostart");
            section(&inner, "Default applications");
            let dc = card(&inner);
            let browser = ComboBoxText::new();
            let b_opts: Vec<String> = ["firefox-esr", "chromium", "epiphany"].iter().map(|s| s.to_string()).collect();
            let b_cur = xdg_default("x-scheme-handler/http");
            let b_list = if b_cur.is_empty() {
                let mut v = vec!["Not set".to_string()]; v.extend(b_opts.clone()); v
            } else if b_opts.contains(&b_cur) { b_opts.clone() } else {
                let mut v = b_opts.clone(); v.push(b_cur.clone()); v
            };
            set_combo_active(&browser, &b_list, if b_cur.is_empty() { "Not set" } else { &b_cur });
            row(&dc, "Browser", &browser);
            let term = ComboBoxText::new();
            let t_opts: Vec<String> = ["vterminal", "xterm"].iter().map(|s| s.to_string()).collect();
            let t_cur = xdg_default("application/x-terminal-emulator");
            let t_list = if t_cur.is_empty() {
                let mut v = vec!["Not set".to_string()]; v.extend(t_opts.clone()); v
            } else if t_opts.contains(&t_cur) { t_opts.clone() } else {
                let mut v = t_opts.clone(); v.push(t_cur.clone()); v
            };
            set_combo_active(&term, &t_list, if t_cur.is_empty() { "Not set" } else { &t_cur });
            row(&dc, "Terminal", &term);
            let editor = ComboBoxText::new();
            let e_opts: Vec<String> = ["volga-notes", "gedit", "mousepad"].iter().map(|s| s.to_string()).collect();
            let e_cur = xdg_default("text/plain");
            let e_list = if e_cur.is_empty() {
                let mut v = vec!["Not set".to_string()]; v.extend(e_opts.clone()); v
            } else if e_opts.contains(&e_cur) { e_opts.clone() } else {
                let mut v = e_opts.clone(); v.push(e_cur.clone()); v
            };
            set_combo_active(&editor, &e_list, if e_cur.is_empty() { "Not set" } else { &e_cur });
            row(&dc, "Text editor", &editor);
            let dst = status_label(&dc);
            let dapply = Button::with_label("Apply default apps");
            dapply.add_css_class("suggested-action");
            {
                let b = browser.clone();
                let t = term.clone();
                let e = editor.clone();
                let st = dst.clone();
                dapply.connect_clicked(move |_| {
                    let bn = b.active_text().map(|s| s.to_string()).unwrap_or_default();
                    let tn = t.active_text().map(|s| s.to_string()).unwrap_or_default();
                    let en = e.active_text().map(|s| s.to_string()).unwrap_or_default();
                    let r1 = apply_mime_default("x-scheme-handler/http text/html", &bn)
                        .and_then(|_| apply_mime_default("x-scheme-handler/https", &bn));
                    let r2 = apply_mime_default("application/x-terminal-emulator", &tn);
                    let r3 = apply_mime_default("text/plain", &en);
                    let mut errs: Vec<String> = Vec::new();
                    if let Err(x) = &r1 { errs.push(format!("browser: {}", x)); }
                    if let Err(x) = &r2 { errs.push(format!("terminal: {}", x)); }
                    if let Err(x) = &r3 { errs.push(format!("editor: {}", x)); }
                    if r1.is_ok() { write_cfg("default_browser", &bn); }
                    if r2.is_ok() { write_cfg("default_terminal", &tn); }
                    if r3.is_ok() { write_cfg("default_editor", &en); }
                    if errs.is_empty() {
                        set_status(&st, &format!("Defaults: browser {}, terminal {}, editor {}", bn, tn, en));
                    } else {
                        set_status(&st, &format!("Some settings were not applied: {}", errs.join("; ")));
                    }
                });
            }
            dc.append(&dapply);

            section(&inner, "Autostart (~/.config/autostart)");
            let ac = card(&inner);
            let autostart_box = GtkBox::new(Orientation::Vertical, 6);
            ac.append(&autostart_box);
            let ref_as = Button::with_label("Refresh autostart list");
            ac.append(&ref_as);
            {
                let ab = autostart_box.clone();
                let build_autostart: Rc<dyn Fn()> = Rc::new(move || {
                    while let Some(c) = ab.first_child() { ab.remove(&c); }
                    let dir = PathBuf::from(home()).join(".config/autostart");
                    let _ = fs::create_dir_all(&dir);
                    let mut any = false;
                    let mut names: Vec<String> = Vec::new();
                    if let Ok(rd) = fs::read_dir(&dir) {
                        for e in rd.flatten() {
                            let fname = e.file_name().to_string_lossy().to_string();
                            if fname.contains(".desktop") { names.push(fname); }
                        }
                    }
                    names.sort();
                    for fname in names {
                        any = true;
                        let enabled = fname.ends_with(".desktop") && !fname.ends_with(".disabled");
                        let display = fname.trim_end_matches(".disabled").to_string();
                        let sw = Switch::new();
                        sw.set_active(enabled);
                        let r = GtkBox::new(Orientation::Horizontal, 8);
                        let l = Label::new(Some(&display));
                        l.set_halign(Align::Start);
                        l.set_hexpand(true);
                        r.append(&l); r.append(&sw);
                        let dir_c = dir.clone();
                        let fname_c = fname.clone();
                        sw.connect_state_set(move |_, active| {
                            let base = fname_c.trim_end_matches(".disabled").to_string();
                            let from = dir_c.join(&fname_c);
                            let to = if active { dir_c.join(&base) } else { dir_c.join(format!("{}.disabled", base)) };
                            if from != to {
                                let _ = fs::rename(&from, &to);
                            }
                            gtk4::glib::Propagation::Proceed
                        });
                        ab.append(&r);
                    }
                    if !any {
                        let l = Label::new(Some("Autostart is empty — add .desktop files to ~/.config/autostart"));
                        l.add_css_class("muted");
                        l.set_halign(Align::Start);
                        ab.append(&l);
                    }
                });
                build_autostart();
                let b = build_autostart.clone();
                ref_as.connect_clicked(move |_| b());
            }
            let _ = autostart_box;
            stack.add_titled(&outer, Some("apps"), "Apps and Autostart");
        }

        // ================= 7. Time & Language =================
        {
            let (outer, inner) = page("Time and Language");
            section(&inner, "Time and time zone");
            let tc = card(&inner);
            let cur_tz = sh("timedatectl show -p Timezone --value 2>/dev/null").trim().to_string();
            let tz_combo = ComboBoxText::new();
            let zones = sh("timedatectl list-timezones 2>/dev/null");
            let mut tz_idx = 0i32;
            let mut n = 0i32;
            for z in zones.lines() {
                tz_combo.append_text(z);
                if z == cur_tz { tz_idx = n; }
                n += 1;
            }
            if n == 0 {
                tz_combo.append_text(if cur_tz.is_empty() { "Europe/Moscow" } else { &cur_tz });
                tz_idx = 0;
            }
            tz_combo.set_active(Some(tz_idx as u32));
            row(&tc, "Time zone", &tz_combo);
            let ntp = Switch::new();
            ntp.set_active(sh("timedatectl show -p NTP --value 2>/dev/null").trim() == "yes");
            row(&tc, "Auto-sync NTP", &ntp);
            let tstatus = status_label(&tc);
            {
                let st = tstatus.clone();
                ntp.connect_state_set(move |_, active| {
                    let o = sh(if active { "timedatectl set-ntp true 2>&1" } else { "timedatectl set-ntp false 2>&1" });
                    set_status(&st, &if o.trim().is_empty() {
                        format!("NTP: {}", if active { "on" } else { "off" })
                    } else { o.trim().to_string() });
                    gtk4::glib::Propagation::Proceed
                });
            }
            let fmt24 = Switch::new();
            fmt24.set_active(read_cfg("time24") != "12");
            row(&tc, "24-hour format", &fmt24);
            {
                let st = tstatus.clone();
                fmt24.connect_state_set(move |_, active| {
                    let v = if active { "24" } else { "12" };
                    write_cfg("time24", v);
                    let gf = if active { "24h" } else { "12h" };
                    let o = sh(&format!("gsettings set org.gnome.desktop.interface clock-format '{}' 2>&1", gf));
                    set_status(&st, &if o.trim().is_empty() {
                        format!("Clock format: {} (Sura UI panel updates within a second).", if active { "24-hour" } else { "12-hour" })
                    } else { o.trim().to_string() });
                    gtk4::glib::Propagation::Proceed
                });
            }
            let tapply = Button::with_label("Apply time zone");
            {
                let tz = tz_combo.clone();
                let st = tstatus.clone();
                tapply.connect_clicked(move |_| {
                    if let Some(z) = tz.active_text() {
                        let o = sh(&format!("timedatectl set-timezone '{}' 2>&1", z));
                        write_cfg("timezone", &z);
                        set_status(&st, &if o.trim().is_empty() { format!("Time zone: {}", z) } else { o.trim().to_string() });
                    }
                });
            }
            tc.append(&tapply);
            let tinfo = Label::new(Some(&sh("timedatectl 2>/dev/null")));
            tinfo.set_halign(Align::Start);
            tinfo.set_wrap(true);
            tinfo.add_css_class("muted");
            tc.append(&tinfo);

            section(&inner, "Interface language");
            let lc = card(&inner);
            let lang = ComboBoxText::new();
            lang.append_text("Russian (ru_RU.UTF-8)");
            lang.append_text("English (en_US.UTF-8)");
            let lang_cur = read_cfg("language");
            lang.set_active(Some(if lang_cur == "en" { 1 } else { 0 }));
            row(&lc, "Sura UI language", &lang);
            let lst = status_label(&lc);
            {
                let st = lst.clone();
                let guard = Rc::new(RefCell::new(lang_cur == "en"));
                lang.connect_changed(move |c| {
                    let is_en = c.active() == Some(1);
                    if *guard.borrow() == is_en { return; }
                    *guard.borrow_mut() = is_en;
                    let key = if is_en { "en" } else { "ru" };
                    let loc = if is_en { "en_US.UTF-8" } else { "ru_RU.UTF-8" };
                    write_cfg("language", key);
                    let _ = fs::write(cfg_path("locale"), format!("{}\n", loc));
                    set_status(&st, &format!("Language saved: {} (applies on next login).", loc));
                });
            }
            stack.add_titled(&outer, Some("time"), "Time and Language");
        }

        // ================= 8. About VolgaOS =================
        {
            let (outer, inner) = page("About VolgaOS");
            section(&inner, "Computer name");
            let hc = card(&inner);
            let host_entry = Entry::new();
            host_entry.set_text(sh("hostname").trim());
            host_entry.set_hexpand(true);
            let hrow = GtkBox::new(Orientation::Horizontal, 8);
            hrow.append(&host_entry);
            let hbtn = Button::with_label("Apply PC name");
            hbtn.add_css_class("suggested-action");
            hrow.append(&hbtn);
            hc.append(&hrow);
            let hst = status_label(&hc);
            {
                let he = host_entry.clone();
                let st = hst.clone();
                hbtn.connect_clicked(move |_| {
                    let h = he.text().trim().to_string();
                    if h.is_empty() { set_status(&st, "Name cannot be empty"); return; }
                    if !h.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
                        set_status(&st, "PC name may contain only letters, digits, '-' and '.'");
                        return;
                    }
                    let o = sh(&format!("hostnamectl set-hostname '{}' 2>&1", h));
                    set_status(&st, &if o.trim().is_empty() { format!("PC name: {}", h) } else { o.trim().to_string() });
                });
            }

            section(&inner, "System");
            let info = GtkBox::new(Orientation::Vertical, 6);
            info.add_css_class("card");
            inner.append(&info);
            let cpu_model = sh("awk -F': ' '/^model name/{print $2; exit}' /proc/cpuinfo 2>/dev/null").trim().to_string();
            let cpu_cores = sh("nproc 2>/dev/null").trim().to_string();
            let mem_total = sh("awk '/^MemTotal:/{printf \"%.1f GB\", $2/1048576}' /proc/meminfo 2>/dev/null").trim().to_string();
            let swap_total = sh("awk '/^SwapTotal:/{printf \"%.1f GB\", $2/1048576}' /proc/meminfo 2>/dev/null").trim().to_string();
            let gpu = detect_gpu();
            let kernel = sh("uname -r").trim().to_string();
            let pretty = sh(". /etc/os-release 2>/dev/null; echo \"$PRETTY_NAME\"").trim().to_string();
            let shell_ver = "Sura UI 1.0 Beta (sura-wm + sura-shell)";
            let lines = [
                ("Distribution", if pretty.is_empty() { "VolgaOS 1.0 Beta \"Lada\"".to_string() } else { format!("{} · VolgaOS 1.0 Beta \"Lada\"", pretty) }),
                ("Shell", shell_ver.to_string()),
                ("Version", "VolgaOS 1.0 Beta \"Lada\"".to_string()),
                ("CPU", if cpu_model.is_empty() { "Not determined".into() } else { format!("{} · {} threads", cpu_model, cpu_cores) }),
                ("RAM", format!("{} (Swap {})", mem_total, swap_total)),
                ("GPU", gpu),
                ("Kernel", kernel),
            ];
            for (k, v) in lines {
                let r = GtkBox::new(Orientation::Horizontal, 10);
                let kl = Label::new(Some(k));
                kl.add_css_class("muted");
                kl.set_width_chars(14);
                kl.set_halign(Align::Start);
                let vl = Label::new(Some(&v));
                vl.set_halign(Align::Start);
                vl.set_hexpand(true);
                vl.set_wrap(true);
                vl.set_selectable(true);
                r.append(&kl); r.append(&vl);
                info.append(&r);
            }

            section(&inner, "Updates");
            let uc = card(&inner);
            let upd_lbl = Label::new(Some("Check available package updates or open the update center."));
            upd_lbl.set_halign(Align::Start);
            upd_lbl.set_wrap(true);
            upd_lbl.add_css_class("muted");
            uc.append(&upd_lbl);
            let chk_btn = Button::with_label("Check package updates");
            {
                let l = upd_lbl.clone();
                chk_btn.connect_clicked(move |_| {
                    let out = sh("apt list --upgradable 2>/dev/null | tail -n +2 | grep -c .");
                    let n = out.trim().parse::<u32>().unwrap_or(0);
                    l.set_text(&if n == 0 {
                        "No package updates available (or apt cache not updated).".to_string()
                    } else {
                        format!("Package updates available: {}. Install via Volzhskiy OTA or apt.", n)
                    });
                });
            }
            uc.append(&chk_btn);
            let ota_btn = Button::with_label("Open Volzhskiy OTA (update center)");
            ota_btn.add_css_class("suggested-action");
            let ota_st = status_label(&uc);
            {
                let st = ota_st.clone();
                ota_btn.connect_clicked(move |_| {
                    let ok = Command::new("/usr/bin/volzhskiy-ota").spawn().is_ok()
                        || Command::new("volzhskiy-ota").spawn().is_ok();
                    set_status(&st, &if ok { "Volzhskiy OTA started." } else { "Failed to start volzhskiy-ota." });
                });
            }
            uc.append(&ota_btn);

            section(&inner, "Users");
            let usc = card(&inner);
            let users = sh("awk -F: '$3 >= 1000 && $3 < 65000 {printf \"%s  UID %s  %s  %s\\n\", $1, $3, $6, $7}' /etc/passwd 2>/dev/null");
            let ul = Label::new(Some(if users.trim().is_empty() { "No users found" } else { users.trim() }));
            ul.set_halign(Align::Start);
            ul.set_wrap(true);
            ul.set_selectable(true);
            usc.append(&ul);
            let cur_user = sh("id -un 2>/dev/null").trim().to_string();
            let who = Label::new(Some(&format!("Current user: {}", cur_user)));
            who.add_css_class("muted");
            who.set_halign(Align::Start);
            usc.append(&who);

            stack.add_titled(&outer, Some("about"), "About VolgaOS");
        }

        // Wire sidebar selection
        {
            let st = stack.clone();
            side_list.connect_row_selected(move |_, row| {
                if let Some(r) = row {
                    let name = match r.index() {
                        0 => "appearance", 1 => "network", 2 => "display", 3 => "input",
                        4 => "power", 5 => "apps", 6 => "time", 7 => "about", _ => "appearance",
                    };
                    st.set_visible_child_name(name);
                }
            });
        }
        let (start_idx, start_name) = match start_page.as_str() {
            "network" | "1" => (1, "network"),
            "display" | "2" => (2, "display"),
            "input" | "3" => (3, "input"),
            "power" | "4" => (4, "power"),
            "apps" | "5" => (5, "apps"),
            "time" | "6" => (6, "time"),
            "about" | "7" => (7, "about"),
            _ => (0, "appearance"),
        };
        stack.set_visible_child_name(start_name);
        if let Some(r) = side_list.row_at_index(start_idx) { side_list.select_row(Some(&r)); }

        window.set_child(Some(&root));
        window.present();
    });
    let _ = app.run();
}

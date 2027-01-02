use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box as GtkBox, EventControllerKey, Orientation};
use gtk4::gdk::{Key, ModifierType};
use vte4::prelude::*;
use vte4::Terminal;
use libadwaita as adw;
use adw::prelude::*;

const APP_CSS: &str = r#"
window, .vt-bg { background-color: #101216; }
.vt-bg { padding: 16px; }
vte-terminal { background-color: #101216; padding: 0; }
"#;

fn rgba(r: f32, g: f32, b: f32, a: f32) -> gdk4::RGBA { gdk4::RGBA::new(r, g, b, a) }

fn palette() -> Vec<gdk4::RGBA> {
    vec![
        rgba(0.063, 0.071, 0.086, 1.0), rgba(0.92, 0.30, 0.38, 1.0),
        rgba(0.35, 0.82, 0.52, 1.0), rgba(0.95, 0.78, 0.35, 1.0),
        rgba(0.35, 0.51, 0.98, 1.0), rgba(0.78, 0.44, 0.92, 1.0),
        rgba(0.32, 0.78, 0.90, 1.0), rgba(0.86, 0.90, 0.97, 1.0),
        rgba(0.35, 0.41, 0.54, 1.0), rgba(1.0, 0.46, 0.52, 1.0),
        rgba(0.52, 0.92, 0.64, 1.0), rgba(1.0, 0.88, 0.56, 1.0),
        rgba(0.55, 0.68, 1.0, 1.0), rgba(0.92, 0.62, 1.0, 1.0),
        rgba(0.52, 0.92, 0.96, 1.0), rgba(0.96, 0.97, 1.0, 1.0),
    ]
}

fn apply_colors(terminal: &Terminal) {
    let fg = rgba(0.90, 0.93, 0.97, 1.0);
    let bg = rgba(0.063, 0.071, 0.086, 1.0); // #101216 matte graphite
    let pal = palette();
    let refs: Vec<&gdk4::RGBA> = pal.iter().collect();
    terminal.set_colors(Some(&fg), Some(&bg), &refs);
}

fn apply_font(terminal: &Terminal, size: i32) {
    let desc = pango::FontDescription::from_string(&format!(
        "JetBrains Mono, DejaVu Sans Mono {}",
        size
    ));
    terminal.set_font(Some(&desc));
}

fn make_terminal(font_size: i32) -> Terminal {
    let terminal = Terminal::new();
    apply_colors(&terminal);
    apply_font(&terminal, font_size);
    terminal.set_cursor_shape(vte4::CursorShape::Ibeam);
    terminal.set_cursor_blink_mode(vte4::CursorBlinkMode::On);
    terminal.set_hexpand(true);
    terminal.set_vexpand(true);
    let cwd = std::env::current_dir().ok().map(|p| p.to_string_lossy().to_string());
    terminal.spawn_async(
        vte4::PtyFlags::DEFAULT,
        cwd.as_deref(),
        &["/bin/bash"],
        &[],
        gtk4::glib::SpawnFlags::DEFAULT,
        || {},
        -1,
        None::<&gtk4::gio::Cancellable>,
        |_| {},
    );
    terminal
}

fn main() {
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.VTerminal").build();
    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(&format!("{}\n{}", include_str!("../../sura-theme.css"), APP_CSS));
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        let window = ApplicationWindow::builder()
            .application(app)
            .title("VTerminal")
            .default_width(980)
            .default_height(640)
            .decorated(false)
            .build();

        let bg = GtkBox::new(Orientation::Vertical, 0);
        bg.add_css_class("vt-bg");
        bg.set_hexpand(true);
        bg.set_vexpand(true);

        let terminal = make_terminal(12);
        bg.append(&terminal);
        window.set_child(Some(&bg));

        // Clean minimal terminal: only copy/paste and font size shortcuts.
        let term_c = terminal.clone();
        let key = EventControllerKey::new();
        key.set_propagation_phase(gtk4::PropagationPhase::Capture);
        key.connect_key_pressed(move |_, key, _, mods| {
            let ctrl = mods.contains(ModifierType::CONTROL_MASK);
            let shift = mods.contains(ModifierType::SHIFT_MASK);
            let ch = key.to_unicode().map(|c| c.to_ascii_lowercase());
            if ctrl && shift && ch == Some('c') {
                term_c.copy_clipboard_format(vte4::Format::Text);
                return gtk4::glib::Propagation::Stop;
            }
            if ctrl && shift && ch == Some('v') {
                term_c.paste_clipboard();
                return gtk4::glib::Propagation::Stop;
            }
            if ctrl && (ch == Some('+') || ch == Some('=') || key == Key::KP_Add) {
                let cur = term_c.font().map(|f| f.size() / pango::SCALE).unwrap_or(12);
                apply_font(&term_c, (cur + 1).min(28));
                return gtk4::glib::Propagation::Stop;
            }
            if ctrl && (ch == Some('-') || ch == Some('_') || key == Key::KP_Subtract) {
                let cur = term_c.font().map(|f| f.size() / pango::SCALE).unwrap_or(12);
                apply_font(&term_c, (cur - 1).max(8));
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
        window.add_controller(key);

        window.present();
        terminal.grab_focus();
    });
    let _ = app.run();
}

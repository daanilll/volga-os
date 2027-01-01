use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Entry, EventControllerKey, GestureClick,
    Label, MenuButton, Notebook, Orientation, Popover, Scale, ScrolledWindow,
};
use gtk4::gdk::{Key, ModifierType};
use vte4::prelude::*;
use vte4::Terminal;
use libadwaita as adw;
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

const CSS: &str = include_str!("../../sura-theme.css");

struct Tab {
    term: Terminal,
    tab_box: GtkBox,
    label: Label,
    title: String,
}

struct State {
    window: ApplicationWindow,
    notebook: Notebook,
    tabs: Vec<Tab>,
    font_size: i32,
    opacity: f64,
    counter: usize,
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> gdk4::RGBA { gdk4::RGBA::new(r, g, b, a) }

fn bg_color(opacity: f64) -> gdk4::RGBA {
    rgba(0.05, 0.08, 0.15, opacity.clamp(0.35, 1.0) as f32)
}

fn palette() -> Vec<gdk4::RGBA> {
    vec![
        rgba(0.05,0.08,0.15,1.0), rgba(0.92,0.30,0.38,1.0),
        rgba(0.35,0.82,0.52,1.0), rgba(0.95,0.78,0.35,1.0),
        rgba(0.35,0.51,0.98,1.0), rgba(0.78,0.44,0.92,1.0),
        rgba(0.32,0.78,0.90,1.0), rgba(0.86,0.90,0.97,1.0),
        rgba(0.35,0.41,0.54,1.0), rgba(1.0,0.46,0.52,1.0),
        rgba(0.52,0.92,0.64,1.0), rgba(1.0,0.88,0.56,1.0),
        rgba(0.55,0.68,1.0,1.0), rgba(0.92,0.62,1.0,1.0),
        rgba(0.52,0.92,0.96,1.0), rgba(0.96,0.97,1.0,1.0),
    ]
}

fn apply_colors(terminal: &Terminal, opacity: f64) {
    let fg = rgba(0.92, 0.95, 1.0, 1.0);
    let bg = bg_color(opacity);
    let pal = palette();
    let refs: Vec<&gdk4::RGBA> = pal.iter().collect();
    terminal.set_colors(Some(&fg), Some(&bg), &refs);
}

fn make_terminal(font_size: i32, opacity: f64) -> Terminal {
    let terminal = Terminal::new();
    apply_colors(&terminal, opacity);
    terminal.set_font(Some(&pango::FontDescription::from_string(&format!("JetBrains Mono {}", font_size))));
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
    terminal.set_hexpand(true);
    terminal.set_vexpand(true);
    terminal
}

fn new_tab(state: &Rc<RefCell<State>>) {
    let (notebook, font_size, opacity) = {
        let Ok(st) = state.try_borrow() else { return };
        (st.notebook.clone(), st.font_size, st.opacity)
    };
    let term = make_terminal(font_size, opacity);
    let scroll = ScrolledWindow::new();
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&term));

    let tab_box = GtkBox::new(Orientation::Horizontal, 6);
    let label = Label::new(Some("bash"));
    let close = Button::with_label("×");
    close.add_css_class("flat");
    close.set_tooltip_text(Some("Close tab"));
    tab_box.append(&label);
    tab_box.append(&close);

    let page = notebook.append_page(&scroll, Some(&tab_box));
    let idx = {
        let Ok(mut st) = state.try_borrow_mut() else { return };
        st.counter += 1;
        let n = st.counter;
        let title = format!("bash {}", n);
        label.set_text(&title);
        st.tabs.push(Tab { term: term.clone(), tab_box: tab_box.clone(), label: label.clone(), title });
        notebook.set_current_page(Some(page));
        st.tabs.len() - 1
    };
    term.grab_focus();

    // Close button
    {
        let s = state.clone();
        close.connect_clicked(move |_| {
            let (nb, page_idx, empty) = {
                let Ok(mut st) = s.try_borrow_mut() else { return };
                let Some(p) = st.notebook.page_num(&scroll) else { return };
                st.notebook.remove_page(Some(p));
                if (p as usize) < st.tabs.len() { st.tabs.remove(p as usize); }
                (st.notebook.clone(), p, st.tabs.is_empty())
            };
            let _ = page_idx;
            if empty {
                let win = s.try_borrow().ok().map(|st| st.window.clone());
                if let Some(w) = win { w.close(); }
            } else {
                let _ = nb;
            }
        });
    }

    // Double click on the tab label -> inline rename
    {
        let s = state.clone();
        let gesture = GestureClick::new();
        gesture.set_button(1);
        let label_c = label.clone();
        let tab_box_c = tab_box.clone();
        let term_c = term.clone();
        gesture.connect_pressed(move |_, n_press, _, _| {
            if n_press != 2 { return; }
            let entry = Entry::new();
            entry.set_text(&label_c.text());
            entry.set_width_chars(11);
            tab_box_c.remove(&label_c);
            tab_box_c.append(&entry);
            entry.grab_focus();
            entry.select_region(0, -1);
            let s_c = s.clone();
            let label_c2 = label_c.clone();
            let tab_box_c2 = tab_box_c.clone();
            let term_c2 = term_c.clone();
            entry.connect_activate(move |e| {
                let new_title = {
                    let t = e.text().trim().to_string();
                    if t.is_empty() { "bash".to_string() } else { t }
                };
                label_c2.set_text(&new_title);
                tab_box_c2.remove(e);
                tab_box_c2.append(&label_c2);
                if let Ok(mut st) = s_c.try_borrow_mut() {
                    if let Some(tab) = st.tabs.iter_mut().find(|t| t.term == term_c2) {
                        tab.title = new_title;
                    }
                }
                term_c2.grab_focus();
            });
        });
        label.add_controller(gesture);
    }
    // keep idx used
    let _ = idx;
}

fn close_current(state: &Rc<RefCell<State>>) {
    let empty = {
        let Ok(mut st) = state.try_borrow_mut() else { return };
        let Some(p) = st.notebook.current_page() else { return };
        st.notebook.remove_page(Some(p));
        if (p as usize) < st.tabs.len() { st.tabs.remove(p as usize); }
        st.tabs.is_empty()
    };
    if empty {
        let win = state.try_borrow().ok().map(|st| st.window.clone());
        if let Some(w) = win { w.close(); }
    }
}

fn feed_preset(state: &Rc<RefCell<State>>, cmd: &str) {
    if let Ok(st) = state.try_borrow() {
        if let Some(p) = st.notebook.current_page() {
            if let Some(tab) = st.tabs.get(p as usize) {
                tab.term.feed_child(format!("{}\n", cmd).as_bytes());
                tab.term.grab_focus();
            }
        }
    }
}

fn main() {
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.VTerminal").build();
    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(CSS);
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

        let vbox = GtkBox::new(Orientation::Vertical, 0);
        let toolbar = GtkBox::new(Orientation::Horizontal, 4);
        toolbar.set_margin_top(4);
        toolbar.set_margin_bottom(4);
        toolbar.set_margin_start(6);
        toolbar.set_margin_end(6);

        let notebook = Notebook::new();
        notebook.set_vexpand(true);
        notebook.set_scrollable(true);
        notebook.set_show_border(false);

        let newtab = Button::with_label("+");
        newtab.set_tooltip_text(Some("New tab (Ctrl+Shift+T)"));
        toolbar.append(&newtab);

        let menu_btn = MenuButton::new();
        menu_btn.set_label("Menu");
        let popover = Popover::new();
        let pop_box = GtkBox::new(Orientation::Vertical, 6);
        pop_box.set_margin_top(10);
        pop_box.set_margin_bottom(10);
        pop_box.set_margin_start(10);
        pop_box.set_margin_end(10);

        let presets = [
            ("System update", "sudo apt-get update && sudo apt-get -y upgrade"),
            ("htop", "htop || top"),
            ("Hardware info", "echo '=== CPU ==='; lscpu | head -20; echo '=== RAM ==='; free -h; echo '=== DISKS ==='; lsblk -o NAME,SIZE,TYPE,MOUNTPOINT"),
        ];
        let mut preset_btns = Vec::new();
        for (label, _) in presets {
            let b = Button::with_label(label);
            b.set_halign(gtk4::Align::Fill);
            pop_box.append(&b);
            preset_btns.push(b);
        }

        let opacity_lbl = Label::new(Some("Background opacity: 92%"));
        opacity_lbl.set_halign(gtk4::Align::Start);
        pop_box.append(&opacity_lbl);
        let opacity_scale = Scale::with_range(Orientation::Horizontal, 40.0, 100.0, 1.0);
        opacity_scale.set_value(92.0);
        opacity_scale.set_hexpand(true);
        pop_box.append(&opacity_scale);
        popover.set_child(Some(&pop_box));
        menu_btn.set_popover(Some(&popover));
        toolbar.append(&menu_btn);

        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        toolbar.append(&spacer);

        vbox.append(&toolbar);
        vbox.append(&notebook);
        window.set_child(Some(&vbox));

        let state = Rc::new(RefCell::new(State {
            window: window.clone(),
            notebook: notebook.clone(),
            tabs: Vec::new(),
            font_size: 12,
            opacity: 0.92,
            counter: 0,
        }));

        new_tab(&state);

        {
            let s = state.clone();
            newtab.connect_clicked(move |_| new_tab(&s));
        }
        for (i, (_, cmd)) in presets.iter().enumerate() {
            let s = state.clone();
            let pop = popover.clone();
            let cmd = cmd.to_string();
            if let Some(b) = preset_btns.get(i) {
                b.connect_clicked(move |_| {
                    pop.popdown();
                    feed_preset(&s, &cmd);
                });
            }
        }
        {
            let s = state.clone();
            let lbl = opacity_lbl.clone();
            opacity_scale.connect_value_changed(move |sc| {
                let value = sc.value();
                lbl.set_text(&format!("Background opacity: {:.0}%", value));
                if let Ok(mut st) = s.try_borrow_mut() {
                    st.opacity = value / 100.0;
                    for tab in &st.tabs {
                        apply_colors(&tab.term, st.opacity);
                    }
                }
            });
        }
        // Window key shortcuts
        {
            let s = state.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(gtk4::PropagationPhase::Capture);
            key.connect_key_pressed(move |_, key, _, mods| {
                let ctrl = mods.contains(ModifierType::CONTROL_MASK);
                let shift = mods.contains(ModifierType::SHIFT_MASK);
                let ch = key.to_unicode().map(|c| c.to_ascii_lowercase());
                if ctrl && shift && ch == Some('t') {
                    new_tab(&s);
                    return glib::Propagation::Stop;
                }
                if ctrl && shift && ch == Some('w') {
                    close_current(&s);
                    return glib::Propagation::Stop;
                }
                if ctrl && shift && ch == Some('c') {
                    if let Ok(st) = s.try_borrow() {
                        if let Some(p) = st.notebook.current_page() {
                            if let Some(tab) = st.tabs.get(p as usize) { tab.term.copy_clipboard_format(vte4::Format::Text); }
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if ctrl && shift && ch == Some('v') {
                    if let Ok(st) = s.try_borrow() {
                        if let Some(p) = st.notebook.current_page() {
                            if let Some(tab) = st.tabs.get(p as usize) { tab.term.paste_clipboard(); }
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if ctrl && (ch == Some('+') || ch == Some('=') || key == Key::KP_Add) {
                    if let Ok(mut st) = s.try_borrow_mut() {
                        st.font_size = (st.font_size + 1).min(28);
                        let size = st.font_size;
                        for tab in &st.tabs {
                            tab.term.set_font(Some(&pango::FontDescription::from_string(&format!("JetBrains Mono {}", size))));
                        }
                    }
                    return glib::Propagation::Stop;
                }
                if ctrl && (ch == Some('-') || ch == Some('_') || key == Key::KP_Subtract) {
                    if let Ok(mut st) = s.try_borrow_mut() {
                        st.font_size = (st.font_size - 1).max(8);
                        let size = st.font_size;
                        for tab in &st.tabs {
                            tab.term.set_font(Some(&pango::FontDescription::from_string(&format!("JetBrains Mono {}", size))));
                        }
                    }
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            window.add_controller(key);
        }

        window.present();
    });
    let _ = app.run();
}

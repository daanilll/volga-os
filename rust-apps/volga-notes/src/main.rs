use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Entry, EventControllerKey, FileChooserAction,
    FileChooserDialog, FileFilter, Label, Notebook, Orientation, ResponseType, ScrolledWindow, TextView,
};
use gtk4::gdk::Key;
use libadwaita as adw;
use adw::prelude::*;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const CSS: &str = include_str!("../../sura-theme.css");

fn data_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".into());
    let p = PathBuf::from(home).join(".local/share/volga-notes");
    let _ = fs::create_dir_all(&p);
    p
}

struct Tab {
    view: TextView,
    tab_box: GtkBox,
    label: Label,
    title: String,
    path: Option<PathBuf>,
    draft: PathBuf,
}

struct State {
    window: ApplicationWindow,
    notebook: Notebook,
    tabs: Vec<Tab>,
    counter: usize,
    find_bar: GtkBox,
    find_entry: Entry,
    replace_entry: Entry,
    counter_lbl: Label,
    status_lbl: Label,
}

fn buffer_text(view: &TextView) -> String {
    let b = view.buffer();
    let (s, e) = b.bounds();
    b.text(&s, &e, false).to_string()
}

fn update_counter(state: &Rc<RefCell<State>>) {
    let (lbl, text) = {
        let Ok(st) = state.try_borrow() else { return };
        let Some(p) = st.notebook.current_page() else { return };
        let Some(tab) = st.tabs.get(p as usize) else { return };
        (st.counter_lbl.clone(), buffer_text(&tab.view))
    };
    let words = text.split_whitespace().count();
    let chars = text.chars().count();
    let lines = if text.is_empty() { 0 } else { text.lines().count() };
    lbl.set_text(&format!("Слов: {} · Символов: {} · Строк: {}", words, chars, lines));
}

fn new_tab(state: &Rc<RefCell<State>>, title: Option<String>, content: Option<String>, path: Option<PathBuf>, draft: Option<PathBuf>) {
    let notebook = match state.try_borrow() { Ok(st) => st.notebook.clone(), Err(_) => return };
    let view = TextView::new();
    view.set_monospace(true);
    view.set_wrap_mode(gtk4::WrapMode::WordChar);
    view.set_left_margin(14);
    view.set_right_margin(14);
    view.set_top_margin(10);
    view.set_bottom_margin(10);
    if let Some(c) = content { view.buffer().set_text(&c); }

    let scroll = ScrolledWindow::new();
    scroll.set_hexpand(true);
    scroll.set_vexpand(true);
    scroll.set_child(Some(&view));

    let tab_box = GtkBox::new(Orientation::Horizontal, 6);
    let label = Label::new(Some(title.as_deref().unwrap_or("Заметка")));
    let close = Button::with_label("×");
    close.add_css_class("flat");
    close.set_tooltip_text(Some("Закрыть вкладку"));
    tab_box.append(&label);
    tab_box.append(&close);

    let page = notebook.append_page(&scroll, Some(&tab_box));
    let (n, draft_path) = {
        let Ok(mut st) = state.try_borrow_mut() else { return };
        st.counter += 1;
        let n = st.counter;
        let draft_path = draft.unwrap_or_else(|| data_dir().join(format!("draft-{}.txt", n)));
        let t = title.unwrap_or_else(|| {
            if let Some(p) = &path {
                p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Заметка".into())
            } else { format!("Заметка {}", n) }
        });
        label.set_text(&t);
        st.tabs.push(Tab {
            view: view.clone(), tab_box: tab_box.clone(), label: label.clone(), title: t,
            path, draft: draft_path,
        });
        notebook.set_current_page(Some(page));
        (n, st.tabs.last().unwrap().draft.clone())
    };
    let _ = (n, draft_path);
    view.grab_focus();

    // Save draft on change (debounced by timeout in main) and update counter.
    {
        let s = state.clone();
        view.buffer().connect_changed(move |_| {
            update_counter(&s);
        });
    }
    // Close tab
    {
        let s = state.clone();
        close.connect_clicked(move |_| {
            let empty = {
                let Ok(mut st) = s.try_borrow_mut() else { return };
                let Some(p) = st.notebook.page_num(&scroll) else { return };
                st.notebook.remove_page(Some(p));
                if (p as usize) < st.tabs.len() { st.tabs.remove(p as usize); }
                st.tabs.is_empty()
            };
            if empty { new_tab(&s, None, None, None, None); }
            update_counter(&s);
        });
    }
    update_counter(state);
}

fn current_tab(state: &Rc<RefCell<State>>) -> Option<(usize, TextView, Option<PathBuf>, PathBuf, Label)> {
    let st = state.try_borrow().ok()?;
    let p = st.notebook.current_page()? as usize;
    let tab = st.tabs.get(p)?;
    Some((p, tab.view.clone(), tab.path.clone(), tab.draft.clone(), tab.label.clone()))
}

fn set_status(state: &Rc<RefCell<State>>, msg: &str) {
    if let Ok(st) = state.try_borrow() { st.status_lbl.set_text(msg); }
}

fn save_to(state: &Rc<RefCell<State>>, path: &Path) {
    if let Some((idx, view, _, _, label)) = current_tab(state) {
        let text = buffer_text(&view);
        match fs::write(path, text) {
            Ok(_) => {
                let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Заметка".into());
                if let Ok(mut st) = state.try_borrow_mut() {
                    if let Some(t) = st.tabs.get_mut(idx) {
                        t.path = Some(path.to_path_buf());
                        t.title = name.clone();
                    }
                }
                label.set_text(&name);
                set_status(state, &format!("Сохранено: {}", path.display()));
            }
            Err(e) => set_status(state, &format!("Ошибка сохранения: {}", e)),
        }
    }
}

fn insert_text(state: &Rc<RefCell<State>>, text: &str) {
    if let Some((_, view, _, _, _)) = current_tab(state) {
        view.buffer().insert_at_cursor(text);
        view.grab_focus();
    }
}

fn find_next(state: &Rc<RefCell<State>>) {
    let (query, (view, from)) = {
        let Ok(st) = state.try_borrow() else { return };
        let Some((_, view, ..)) = current_tab(state) else { return };
        (st.find_entry.text().to_string(), (view.clone(), 0i32))
    };
    let _ = from;
    if query.is_empty() { return; }
    let text = buffer_text(&view);
    let b = view.buffer();
    let cur = b.cursor_position().max(0) as usize;
    let lower = text.to_lowercase();
    let q = query.to_lowercase();
    let pos = lower[cur.min(lower.len())..].find(&q).map(|p| p + cur).or_else(|| lower.find(&q));
    if let Some(pos) = pos {
        let start_off = text[..pos].chars().count() as i32;
        let len = query.chars().count() as i32;
        let mut it = b.iter_at_offset(start_off);
        let mut end = b.iter_at_offset(start_off + len);
        b.select_range(&it, &end);
        view.scroll_to_iter(&mut it, 0.2, false, 0.0, 0.0);
        set_status(state, &format!("Найдено: {}", query));
    } else {
        set_status(state, &format!("Не найдено: {}", query));
    }
}

fn replace_all(state: &Rc<RefCell<State>>) {
    let (query, repl) = {
        let Ok(st) = state.try_borrow() else { return };
        (st.find_entry.text().to_string(), st.replace_entry.text().to_string())
    };
    if query.is_empty() { return; }
    if let Some((_, view, ..)) = current_tab(state) {
        let text = buffer_text(&view);
        let n = text.matches(&query).count();
        view.buffer().set_text(&text.replace(&query, &repl));
        set_status(state, &format!("Заменено вхождений: {}", n));
    }
}

fn main() {
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.Notes").build();
    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Notes")
            .default_width(920)
            .default_height(660)
            .decorated(false)
            .build();

        let vbox = GtkBox::new(Orientation::Vertical, 0);
        let toolbar = GtkBox::new(Orientation::Horizontal, 5);
        toolbar.set_margin_top(5);
        toolbar.set_margin_bottom(5);
        toolbar.set_margin_start(8);
        toolbar.set_margin_end(8);

        let btn_new = Button::with_label("+ Вкладка");
        let btn_open = Button::with_label("Открыть");
        let btn_save = Button::with_label("Сохранить");
        let btn_saveas = Button::with_label("Сохранить как");
        let btn_export = Button::with_label("Экспорт .txt/.md");
        for b in [&btn_new, &btn_open, &btn_save, &btn_saveas, &btn_export] { toolbar.append(b); }

        // Insert panel
        let btn_date = Button::with_label("Дата/время");
        let btn_check = Button::with_label("Чек-лист");
        let btn_sep = Button::with_label("Разделитель");
        for b in [&btn_date, &btn_check, &btn_sep] { toolbar.append(b); }

        let spacer = GtkBox::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        toolbar.append(&spacer);
        let btn_find = Button::with_label("Поиск/Замена");
        toolbar.append(&btn_find);

        vbox.append(&toolbar);

        // Find/replace bar
        let find_bar = GtkBox::new(Orientation::Horizontal, 6);
        find_bar.set_margin_start(8);
        find_bar.set_margin_end(8);
        find_bar.set_margin_bottom(6);
        let find_entry = Entry::new();
        find_entry.set_placeholder_text(Some("Найти..."));
        find_entry.set_hexpand(true);
        let replace_entry = Entry::new();
        replace_entry.set_placeholder_text(Some("Заменить на..."));
        replace_entry.set_hexpand(true);
        let btn_find_next = Button::with_label("Найти");
        let btn_replace_all = Button::with_label("Заменить все");
        let btn_find_close = Button::with_label("×");
        find_bar.append(&find_entry);
        find_bar.append(&replace_entry);
        find_bar.append(&btn_find_next);
        find_bar.append(&btn_replace_all);
        find_bar.append(&btn_find_close);
        find_bar.set_visible(false);
        vbox.append(&find_bar);

        let notebook = Notebook::new();
        notebook.set_scrollable(true);
        notebook.set_vexpand(true);
        vbox.append(&notebook);

        let status_row = GtkBox::new(Orientation::Horizontal, 10);
        status_row.set_margin_top(4);
        status_row.set_margin_bottom(4);
        status_row.set_margin_start(10);
        status_row.set_margin_end(10);
        let counter_lbl = Label::new(Some("Слов: 0 · Символов: 0 · Строк: 0"));
        counter_lbl.add_css_class("muted");
        let status_lbl = Label::new(Some("Готово"));
        status_lbl.add_css_class("muted");
        status_lbl.set_hexpand(true);
        status_lbl.set_halign(gtk4::Align::End);
        status_row.append(&counter_lbl);
        status_row.append(&status_lbl);
        vbox.append(&status_row);

        window.set_child(Some(&vbox));

        let state = Rc::new(RefCell::new(State {
            window: window.clone(),
            notebook: notebook.clone(),
            tabs: Vec::new(),
            counter: 0,
            find_bar: find_bar.clone(),
            find_entry: find_entry.clone(),
            replace_entry: replace_entry.clone(),
            counter_lbl: counter_lbl.clone(),
            status_lbl: status_lbl.clone(),
        }));

        // Load saved drafts starting with legacy notes.txt
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home/volga".into());
        let legacy = PathBuf::from(&home).join(".local/share/volga-notes/notes.txt");
        if legacy.exists() {
            if let Ok(s) = fs::read_to_string(&legacy) {
                new_tab(&state, Some("notes.txt".into()), Some(s), Some(legacy.clone()), Some(legacy.clone()));
            }
        }
        let mut drafts: Vec<PathBuf> = fs::read_dir(data_dir()).ok().map(|rd| {
            rd.flatten().map(|e| e.path())
                .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("draft-")).unwrap_or(false))
                .collect()
        }).unwrap_or_default();
        drafts.sort();
        for d in drafts {
            let content = fs::read_to_string(&d).unwrap_or_default();
            let title = d.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Заметка".into());
            new_tab(&state, Some(title), Some(content), None, Some(d));
        }
        if state.borrow().tabs.is_empty() {
            new_tab(&state, None, None, None, None);
        }

        // New tab
        {
            let s = state.clone();
            btn_new.connect_clicked(move |_| new_tab(&s, None, None, None, None));
        }
        // Open
        {
            let s = state.clone();
            let w = window.clone();
            btn_open.connect_clicked(move |_| {
                let dlg = FileChooserDialog::new(
                    Some("Открыть заметку"), Some(&w), FileChooserAction::Open,
                    &[("Отмена", ResponseType::Cancel), ("Открыть", ResponseType::Accept)],
                );
                let s_c = s.clone();
                dlg.connect_response(move |d, r| {
                    if r == ResponseType::Accept {
                        if let Some(path) = d.file().and_then(|f| f.path()) {
                            if let Ok(text) = fs::read_to_string(&path) {
                                new_tab(&s_c, None, Some(text), Some(path), None);
                            }
                        }
                    }
                    d.close();
                });
                dlg.show();
            });
        }
        // Save
        {
            let s = state.clone();
            let w = window.clone();
            btn_save.connect_clicked(move |_| {
                if let Some((_, _, path, draft, _)) = current_tab(&s) {
                    match path {
                        Some(p) => save_to(&s, &p.clone()),
                        None => save_to(&s, &draft),
                    }
                }
                let _ = &w;
            });
        }
        // Save as / export helper closures
        let make_save_dialog = {
            let s = state.clone();
            let w = window.clone();
            Rc::new(move |title: &str, filter_md: bool, default_ext: &str| {
                let default_ext = default_ext.to_string();
                let dlg = FileChooserDialog::new(
                    Some(title), Some(&w), FileChooserAction::Save,
                    &[("Отмена", ResponseType::Cancel), ("Сохранить", ResponseType::Accept)],
                );
                if let Some((_, _, path, _, label)) = current_tab(&s) {
                    let name = path.and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                        .unwrap_or_else(|| format!("{}.{}", label.text(), default_ext));
                    dlg.set_current_name(&name);
                }
                if filter_md {
                    let f_txt = FileFilter::new();
                    f_txt.set_name(Some("Текстовый файл (*.txt)"));
                    f_txt.add_suffix("txt");
                    let f_md = FileFilter::new();
                    f_md.set_name(Some("Markdown (*.md)"));
                    f_md.add_suffix("md");
                    dlg.add_filter(&f_txt);
                    dlg.add_filter(&f_md);
                }
                let s_c = s.clone();
                let de = default_ext.clone();
                dlg.connect_response(move |d, r| {
                    if r == ResponseType::Accept {
                        if let Some(mut path) = d.file().and_then(|f| f.path()) {
                            if path.extension().is_none() { path.set_extension(&de); }
                            save_to(&s_c, &path);
                        }
                    }
                    d.close();
                });
                dlg.show();
            })
        };
        {
            let mk = make_save_dialog.clone();
            btn_saveas.connect_clicked(move |_| mk("Сохранить как", false, "txt"));
        }
        {
            let mk = make_save_dialog.clone();
            btn_export.connect_clicked(move |_| mk("Экспорт заметки", true, "txt"));
        }
        // Insert panel
        {
            let s = state.clone();
            btn_date.connect_clicked(move |_| {
                if let Ok(dt) = gtk4::glib::DateTime::now_local() {
                    let d = dt.format("%d.%m.%Y %H:%M").map(|s| s.to_string()).unwrap_or_default();
                    insert_text(&s, &format!("{} ", d));
                }
            });
        }
        {
            let s = state.clone();
            btn_check.connect_clicked(move |_| insert_text(&s, "- [ ] "));
        }
        {
            let s = state.clone();
            btn_sep.connect_clicked(move |_| insert_text(&s, "\n---\n"));
        }
        // Find bar
        {
            let s = state.clone();
            btn_find.connect_clicked(move |_| {
                if let Ok(st) = s.try_borrow_mut() {
                    st.find_bar.set_visible(true);
                    st.find_entry.grab_focus();
                }
            });
        }
        {
            let s = state.clone();
            btn_find_next.connect_clicked(move |_| find_next(&s));
        }
        {
            let s = state.clone();
            btn_replace_all.connect_clicked(move |_| replace_all(&s));
        }
        {
            let s = state.clone();
            btn_find_close.connect_clicked(move |_| {
                if let Ok(st) = s.try_borrow() { st.find_bar.set_visible(false); }
            });
        }
        {
            let s = state.clone();
            find_entry.connect_activate(move |_| find_next(&s));
        }
        // Page switch updates counter and close-on-ctrl-w
        {
            let s = state.clone();
            notebook.connect_switch_page(move |_, _, _| update_counter(&s));
        }
        // Keyboard shortcuts
        {
            let s = state.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(gtk4::PropagationPhase::Capture);
            key.connect_key_pressed(move |_, key, _, mods| {
                let ctrl = mods.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
                let ch = key.to_unicode().map(|c| c.to_ascii_lowercase());
                if key == Key::Escape {
                    if let Ok(st) = s.try_borrow() { if st.find_bar.is_visible() { st.find_bar.set_visible(false); return gtk4::glib::Propagation::Stop; } }
                }
                if ctrl && ch == Some('f') {
                    if let Ok(st) = s.try_borrow() { st.find_bar.set_visible(true); st.find_entry.grab_focus(); }
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && ch == Some('s') {
                    let target = current_tab(&s).and_then(|(_, _, p, d, _)| p.or(Some(d)));
                    if let Some(p) = target { save_to(&s, &p); }
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && ch == Some('n') {
                    new_tab(&s, None, None, None, None);
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && ch == Some('w') {
                    let empty = {
                        let mut st = match s.try_borrow_mut() { Ok(st) => st, Err(_) => return gtk4::glib::Propagation::Proceed };
                        if let Some(p) = st.notebook.current_page() {
                            st.notebook.remove_page(Some(p));
                            if (p as usize) < st.tabs.len() { st.tabs.remove(p as usize); }
                        }
                        st.tabs.is_empty()
                    };
                    if empty { new_tab(&s, None, None, None, None); }
                    update_counter(&s);
                    return gtk4::glib::Propagation::Stop;
                }
                gtk4::glib::Propagation::Proceed
            });
            window.add_controller(key);
        }
        // Autosave drafts every 5 seconds
        {
            let s = state.clone();
            gtk4::glib::timeout_add_seconds_local(5, move || {
                if let Ok(st) = s.try_borrow() {
                    for tab in &st.tabs {
                        let text = buffer_text(&tab.view);
                        let _ = fs::write(&tab.draft, text);
                    }
                }
                gtk4::glib::ControlFlow::Continue
            });
        }

        window.present();
    });
    let _ = app.run();
}

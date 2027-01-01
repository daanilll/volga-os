use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, Entry, EventControllerKey, FlowBox,
    FlowBoxChild, GestureClick, Label, ListBox, ListBoxRow, Orientation, Popover, ScrolledWindow, Stack,
    Widget, Window,
};
use gtk4::gdk::Key;
use libadwaita as adw;
use adw::prelude::*;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::os::unix::fs::PermissionsExt;

const CSS: &str = include_str!("../../sura-theme.css");

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/home/volga".into()))
}

fn trash_dir() -> PathBuf { home_dir().join(".local/share/Trash") }

fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let mut p = dir.join(name);
    if !p.exists() { return p; }
    let base = Path::new(name);
    let stem = base.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name.into());
    let ext = base.extension().map(|s| s.to_string_lossy().to_string());
    for i in 1..10000 {
        let nm = match &ext { Some(e) => format!("{} ({})", stem, i), None => format!("{} ({})", stem, i) };
        let q = match &ext { Some(e) => dir.join(format!("{}.{}", nm, e)), None => dir.join(nm) };
        if !q.exists() { p = q; break; }
    }
    p
}

fn copy_rec(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_rec(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(parent) = dst.parent() { let _ = fs::create_dir_all(parent); }
        fs::copy(src, dst).map(|_| ())
    }
}

fn move_path(src: &Path, dst: &Path) -> std::io::Result<()> {
    match fs::rename(src, dst) {
        Ok(_) => Ok(()),
        Err(_) => { copy_rec(src, dst)?; if src.is_dir() { fs::remove_dir_all(src) } else { fs::remove_file(src) } }
    }
}

fn move_to_trash(path: &Path) -> Result<(), String> {
    let files = trash_dir().join("files");
    let info = trash_dir().join("info");
    let _ = fs::create_dir_all(&files);
    let _ = fs::create_dir_all(&info);
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).ok_or("Нет имени файла")?;
    let target = unique_path(&files, &name);
    let tname = target.file_name().unwrap().to_string_lossy().to_string();
    move_path(path, &target).map_err(|e| e.to_string())?;
    let date = gtk4::glib::DateTime::now_local().ok()
        .and_then(|d| d.format("%Y-%m-%dT%H:%M:%S").ok().map(|s| s.to_string()))
        .unwrap_or_else(|| "2026-01-01T00:00:00".into());
    let _ = fs::write(info.join(format!("{}.trashinfo", tname)), format!("[Trash Info]\nPath={}\nDeletionDate={}\n", path.display(), date));
    Ok(())
}

fn list_entries(dir: &Path, show_hidden: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') { continue; }
            out.push(p);
        }
    }
    out.sort_by(|a, b| {
        let da = a.is_dir(); let db = b.is_dir();
        db.cmp(&da).then_with(|| a.file_name().map(|s| s.to_string_lossy().to_lowercase()).cmp(&b.file_name().map(|s| s.to_string_lossy().to_lowercase())))
    });
    out
}

fn search_entries(root: &Path, show_hidden: bool, q: &str) -> Vec<PathBuf> {
    fn walk(dir: &Path, show_hidden: bool, q: &str, depth: usize, out: &mut Vec<PathBuf>) {
        if depth > 6 || out.len() >= 800 { return; }
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') { continue; }
            if name.to_lowercase().contains(q) { out.push(p.clone()); }
            if p.is_dir() && !p.is_symlink() { walk(&p, show_hidden, q, depth + 1, out); }
        }
    }
    let mut out = Vec::new();
    walk(root, show_hidden, &q.to_lowercase(), 0, &mut out);
    out.truncate(800);
    out
}

fn icon_for(p: &Path) -> &'static str {
    if p.is_dir() { return "📁"; }
    match p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase().as_str() {
        "txt" | "md" | "log" | "conf" => "📝",
        "png" | "jpg" | "jpeg" | "svg" | "webp" => "🖼",
        "mp3" | "ogg" | "wav" | "flac" => "🎵",
        "mp4" | "mkv" | "webm" => "🎬",
        "zip" | "tar" | "gz" | "xz" => "📦",
        "pdf" => "📕",
        "sh" | "py" | "rs" | "c" | "js" => "⚙",
        _ => "📄",
    }
}

fn human_size(meta: &fs::Metadata) -> String {
    if meta.is_dir() { return "—".into(); }
    let b = meta.len() as f64;
    if b > 1_073_741_824.0 { format!("{:.1} ГБ", b / 1_073_741_824.0) }
    else if b > 1_048_576.0 { format!("{:.1} МБ", b / 1_048_576.0) }
    else if b > 1024.0 { format!("{:.1} КБ", b / 1024.0) }
    else { format!("{} Б", b as u64) }
}

struct State {
    window: ApplicationWindow,
    current: PathBuf,
    history: Vec<PathBuf>,
    history_idx: usize,
    show_hidden: bool,
    query: String,
    selected: Option<PathBuf>,
    clipboard: Option<(PathBuf, bool)>,
    grid: FlowBox,
    list: ListBox,
    stack: Stack,
    path_entry: Entry,
    search_entry: Entry,
    status: Label,
    view_btn: Button,
    hidden_btn: Button,
}

fn status(state: &Rc<RefCell<State>>, msg: &str) {
    if let Ok(st) = state.try_borrow() { st.status.set_text(msg); }
}

fn refresh(state: &Rc<RefCell<State>>) {
    let (cur, show_hidden, query, grid, list, path_entry, status_lbl) = {
        let Ok(st) = state.try_borrow() else { return };
        (st.current.clone(), st.show_hidden, st.query.clone(), st.grid.clone(), st.list.clone(), st.path_entry.clone(), st.status.clone())
    };
    path_entry.set_text(&cur.display().to_string());
    while let Some(c) = grid.first_child() { grid.remove(&c); }
    while let Some(c) = list.first_child() { list.remove(&c); }
    let entries = if query.trim().is_empty() { list_entries(&cur, show_hidden) } else { search_entries(&cur, show_hidden, query.trim()) };
    for p in &entries {
        let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let icon = icon_for(p);
        let meta = fs::metadata(p).ok();

        // Grid cell
        let cell = FlowBoxChild::new();
        cell.set_widget_name(&p.display().to_string());
        let vb = GtkBox::new(Orientation::Vertical, 4);
        vb.set_size_request(106, 86);
        vb.set_margin_top(6); vb.set_margin_bottom(6);
        let ic = Label::new(Some(icon));
        ic.add_css_class("page-title");
        let nm = Label::new(Some(&name));
        nm.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
        nm.set_max_width_chars(14);
        nm.set_justify(gtk4::Justification::Center);
        vb.append(&ic); vb.append(&nm);
        cell.set_child(Some(&vb));
        grid.append(&cell);

        // List row
        let row = ListBoxRow::new();
        row.set_widget_name(&p.display().to_string());
        let hb = GtkBox::new(Orientation::Horizontal, 10);
        hb.set_margin_top(3); hb.set_margin_bottom(3);
        hb.set_margin_start(6); hb.set_margin_end(6);
        let lic = Label::new(Some(icon));
        let lnm = Label::new(Some(&name));
        lnm.set_hexpand(true);
        lnm.set_halign(Align::Start);
        lnm.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        let sz = Label::new(Some(&meta.as_ref().map(human_size).unwrap_or_default()));
        sz.add_css_class("muted");
        let ty = Label::new(Some(if p.is_dir() { "Папка" } else { "Файл" }));
        ty.add_css_class("muted");
        ty.set_width_chars(7);
        hb.append(&lic); hb.append(&lnm); hb.append(&ty); hb.append(&sz);
        row.set_child(Some(&hb));
        list.append(&row);
    }
    status_lbl.set_text(&format!("Элементов: {}{}", entries.len(), if query.trim().is_empty() { "" } else { " (поиск)" }));
}

fn navigate(state: &Rc<RefCell<State>>, path: PathBuf) {
    {
        let Ok(mut st) = state.try_borrow_mut() else { return };
        if !path.is_dir() { return; }
        let keep = st.history_idx + 1;
        st.history.truncate(keep);
        st.history.push(path.clone());
        let hi = st.history.len() - 1;
        st.history_idx = hi;
        st.current = path;
        st.selected = None;
        st.query.clear();
        st.search_entry.set_text("");
    }
    refresh(state);
}

fn open_path(state: &Rc<RefCell<State>>, p: PathBuf) {
    if p.is_dir() { navigate(state, p); }
    else { let _ = Command::new("xdg-open").arg(&p).spawn(); }
}

fn prompt(parent: &ApplicationWindow, title: &str, initial: &str, cb: impl Fn(String) + 'static) {
    let win = Window::builder().title(title).transient_for(parent).modal(true).default_width(380).build();
    let vb = GtkBox::new(Orientation::Vertical, 10);
    vb.set_margin_top(14); vb.set_margin_bottom(14); vb.set_margin_start(14); vb.set_margin_end(14);
    let lbl = Label::new(Some(title));
    lbl.set_halign(Align::Start);
    let entry = Entry::new();
    entry.set_text(initial);
    entry.set_activates_default(true);
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let cancel = Button::with_label("Отмена");
    let ok = Button::with_label("ОК");
    ok.add_css_class("suggested-action");
    row.append(&cancel); row.append(&ok);
    row.set_halign(Align::End);
    vb.append(&lbl); vb.append(&entry); vb.append(&row);
    win.set_child(Some(&vb));
    let cb = Rc::new(cb);
    {
        let w = win.clone();
        cancel.connect_clicked(move |_| w.close());
    }
    {
        let w = win.clone();
        let e = entry.clone();
        let cb = cb.clone();
        ok.connect_clicked(move |_| {
            let t = e.text().trim().to_string();
            if !t.is_empty() { cb(t); }
            w.close();
        });
    }
    {
        let w = win.clone();
        let e = entry.clone();
        let cb = cb.clone();
        entry.connect_activate(move |_| {
            let t = e.text().trim().to_string();
            if !t.is_empty() { cb(t); }
            w.close();
        });
    }
    win.present();
    entry.grab_focus();
}

fn main() {
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.Files").build();
    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Files")
            .default_width(1080)
            .default_height(680)
            .decorated(false)
            .build();

        let root = GtkBox::new(Orientation::Horizontal, 0);
        // Sidebar
        let sidebar = GtkBox::new(Orientation::Vertical, 4);
        sidebar.set_width_request(195);
        sidebar.set_margin_top(8); sidebar.set_margin_bottom(8);
        sidebar.set_margin_start(8);
        let side_title = Label::new(Some("Файлы"));
        side_title.add_css_class("section-title");
        side_title.set_halign(Align::Start);
        sidebar.append(&side_title);
        let side_items = [
            ("🏠  Домашняя", home_dir()),
            ("🖥  Рабочий стол", home_dir().join("Desktop")),
            ("📄  Документы", home_dir().join("Documents")),
            ("⬇  Загрузки", home_dir().join("Downloads")),
            ("🖼  Изображения", home_dir().join("Pictures")),
            ("🗑  Корзина", trash_dir().join("files")),
            ("/  Корень", PathBuf::from("/")),
        ];
        let sidebar_list = ListBox::new();
        sidebar_list.set_selection_mode(gtk4::SelectionMode::Single);
        for (name, _) in &side_items {
            let r = ListBoxRow::new();
            let l = Label::new(Some(*name));
            l.set_halign(Align::Start);
            l.set_margin_top(5); l.set_margin_bottom(5); l.set_margin_start(6);
            r.set_child(Some(&l));
            sidebar_list.append(&r);
        }
        let sc_side = ScrolledWindow::new();
        sc_side.set_vexpand(true);
        sc_side.set_child(Some(&sidebar_list));
        sidebar.append(&sc_side);
        root.append(&sidebar);

        // Main area
        let mainbox = GtkBox::new(Orientation::Vertical, 0);
        mainbox.set_hexpand(true);

        // Row 1: navigation
        let nav = GtkBox::new(Orientation::Horizontal, 4);
        nav.set_margin_top(6); nav.set_margin_bottom(4); nav.set_margin_start(8); nav.set_margin_end(8);
        let btn_back = Button::with_label("←");
        let btn_fwd = Button::with_label("→");
        let btn_up = Button::with_label("↑");
        let path_entry = Entry::new();
        path_entry.set_hexpand(true);
        path_entry.set_placeholder_text(Some("Путь..."));
        let search_entry = Entry::new();
        search_entry.set_placeholder_text(Some("Поиск в папке..."));
        search_entry.set_width_request(190);
        let view_btn = Button::with_label("Сетка");
        let hidden_btn = Button::with_label("👁 Скрытые");
        let btn_newdir = Button::with_label("+ Новая папка");
        btn_newdir.add_css_class("flat");
        hidden_btn.add_css_class("flat");
        nav.append(&btn_back); nav.append(&btn_fwd); nav.append(&btn_up);
        nav.append(&path_entry); nav.append(&search_entry); nav.append(&btn_newdir); nav.append(&view_btn); nav.append(&hidden_btn);
        mainbox.append(&nav);

        // Single clean navigation row only; file actions live in right-click context menu.

        // Content stack: grid and list
        let stack = Stack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);
        let grid_scroll = ScrolledWindow::new();
        grid_scroll.set_vexpand(true); grid_scroll.set_hexpand(true);
        let grid = FlowBox::new();
        grid.set_selection_mode(gtk4::SelectionMode::Single);
        grid.set_homogeneous(true);
        grid.set_max_children_per_line(9);
        grid.set_valign(Align::Start);
        grid.set_halign(Align::Fill);
        grid.set_margin_top(8); grid.set_margin_bottom(8);
        grid.set_margin_start(10); grid.set_margin_end(10);
        grid_scroll.set_child(Some(&grid));
        let list_scroll = ScrolledWindow::new();
        list_scroll.set_vexpand(true); list_scroll.set_hexpand(true);
        let list = ListBox::new();
        list.set_selection_mode(gtk4::SelectionMode::Single);
        list_scroll.set_child(Some(&list));
        stack.add_named(&grid_scroll, Some("grid"));
        stack.add_named(&list_scroll, Some("list"));
        stack.set_visible_child_name("grid");
        mainbox.append(&stack);

        let status_lbl = Label::new(Some("Готово"));
        status_lbl.add_css_class("muted");
        status_lbl.set_halign(Align::Start);
        status_lbl.set_margin_start(10); status_lbl.set_margin_bottom(5);
        mainbox.append(&status_lbl);

        root.append(&mainbox);
        window.set_child(Some(&root));

        let home = home_dir();
        let state = Rc::new(RefCell::new(State {
            window: window.clone(),
            current: home.clone(),
            history: vec![home],
            history_idx: 0,
            show_hidden: false,
            query: String::new(),
            selected: None,
            clipboard: None,
            grid: grid.clone(),
            list: list.clone(),
            stack: stack.clone(),
            path_entry: path_entry.clone(),
            search_entry: search_entry.clone(),
            status: status_lbl.clone(),
            view_btn: view_btn.clone(),
            hidden_btn: hidden_btn.clone(),
        }));
        refresh(&state);

        // Navigation buttons
        {
            let s = state.clone();
            btn_back.connect_clicked(move |_| {
                let target = { let mut st = s.borrow_mut(); if st.history_idx > 0 { st.history_idx -= 1; st.current = st.history[st.history_idx].clone(); true } else { false } };
                if target { refresh(&s); }
            });
        }
        {
            let s = state.clone();
            btn_fwd.connect_clicked(move |_| {
                let target = { let mut st = s.borrow_mut(); if st.history_idx + 1 < st.history.len() { st.history_idx += 1; st.current = st.history[st.history_idx].clone(); true } else { false } };
                if target { refresh(&s); }
            });
        }
        {
            let s = state.clone();
            btn_up.connect_clicked(move |_| {
                let parent = { let st = s.borrow(); st.current.parent().map(|p| p.to_path_buf()) };
                if let Some(p) = parent { navigate(&s, p); }
            });
        }
        {
            let s = state.clone();
            path_entry.connect_activate(move |e| {
                let p = PathBuf::from(e.text().to_string());
                if p.is_dir() { navigate(&s, p); } else { status(&s, "Путь не найден"); }
            });
        }
        {
            let s = state.clone();
            search_entry.connect_changed(move |e| {
                if let Ok(mut st) = s.try_borrow_mut() { st.query = e.text().to_string(); }
                refresh(&s);
            });
        }
        // Sidebar
        {
            let s = state.clone();
            sidebar_list.set_activate_on_single_click(true);
            sidebar_list.connect_row_activated(move |_, row| {
                let idx = row.index() as usize;
                if let Some((_, p)) = side_items.get(idx) {
                    if p.exists() { navigate(&s, p.clone()); } else { status(&s, "Папка ещё не создана"); }
                }
            });
        }
        // Selection grid/list
        {
            let s = state.clone();
            grid.connect_selected_children_changed(move |g| {
                let sel = g.selected_children().first().map(|c| PathBuf::from(c.widget_name().to_string()));
                if let Ok(mut st) = s.try_borrow_mut() { st.selected = sel; }
            });
        }
        {
            let s = state.clone();
            list.connect_row_selected(move |_, row| {
                let sel = row.map(|r| PathBuf::from(r.widget_name().to_string()));
                if let Ok(mut st) = s.try_borrow_mut() { st.selected = sel; }
            });
        }
        // Open on activation
        {
            let s = state.clone();
            grid.connect_child_activated(move |_, child| {
                let p = PathBuf::from(child.widget_name().to_string());
                open_path(&s, p);
            });
        }
        {
            let s = state.clone();
            list.connect_row_activated(move |_, row| {
                let p = PathBuf::from(row.widget_name().to_string());
                open_path(&s, p);
            });
        }
        // View toggle
        {
            let s = state.clone();
            let b = view_btn.clone();
            view_btn.connect_clicked(move |_| {
                let is_grid = { let st = s.borrow(); st.stack.visible_child_name().map(|n| n == "grid").unwrap_or(true) };
                if is_grid { s.borrow().stack.set_visible_child_name("list"); b.set_label("Список"); }
                else { s.borrow().stack.set_visible_child_name("grid"); b.set_label("Сетка"); }
            });
        }
        // Hidden toggle
        {
            let s = state.clone();
            let b = hidden_btn.clone();
            hidden_btn.connect_clicked(move |_| {
                let v = { let mut st = s.borrow_mut(); st.show_hidden = !st.show_hidden; st.show_hidden };
                if v { b.add_css_class("suggested-action"); } else { b.remove_css_class("suggested-action"); }
                refresh(&s);
            });
        }
        // New folder
        {
            let s = state.clone();
            let w = window.clone();
            btn_newdir.connect_clicked(move |_| {
                let cur = s.borrow().current.clone();
                let s2 = s.clone();
                prompt(&w, "Новая папка", "Новая папка", move |name| {
                    let target = unique_path(&cur, &name);
                    match fs::create_dir(&target) {
                        Ok(_) => { status(&s2, &format!("Создана папка: {}", target.display())); refresh(&s2); }
                        Err(e) => status(&s2, &format!("Ошибка: {}", e)),
                    }
                });
            });
        }
        // New file action (used by context menu)
        let do_newfile: Rc<dyn Fn()> = {
            let s = state.clone();
            let w = window.clone();
            Rc::new(move || {
                let cur = s.borrow().current.clone();
                let s2 = s.clone();
                prompt(&w, "Новый файл", "файл.txt", move |name| {
                    let target = unique_path(&cur, &name);
                    match fs::write(&target, "") {
                        Ok(_) => { status(&s2, &format!("Создан файл: {}", target.display())); refresh(&s2); }
                        Err(e) => status(&s2, &format!("Ошибка: {}", e)),
                    }
                });
            })
        };
        // Rename
        let do_rename: Rc<dyn Fn()> = {
            let s = state.clone();
            let w = window.clone();
            Rc::new(move || {
                let sel = s.borrow().selected.clone();
                let Some(path) = sel else { status(&s, "Выберите файл для переименования"); return };
                let initial = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(home_dir);
                let s2 = s.clone();
                prompt(&w, "Переименовать", &initial, move |name| {
                    let target = parent.join(&name);
                    if target.exists() && target != path { status(&s2, "Имя уже существует"); return; }
                    match fs::rename(&path, &target) {
                        Ok(_) => { status(&s2, &format!("Переименовано в {}", name)); refresh(&s2); }
                        Err(e) => status(&s2, &format!("Ошибка: {}", e)),
                    }
                });
            })
        };
        // Paste
        let do_paste: Rc<dyn Fn()> = {
            let s = state.clone();
            Rc::new(move || {
                let (clip, cur) = { let st = s.borrow(); (st.clipboard.clone(), st.current.clone()) };
                let Some((src, cut)) = clip else { status(&s, "Буфер пуст"); return };
                if !src.exists() { status(&s, "Исходный файл не найден"); return; }
                let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".into());
                let target = unique_path(&cur, &name);
                let res = if cut { move_path(&src, &target) } else { copy_rec(&src, &target) };
                match res {
                    Ok(_) => {
                        if cut { s.borrow_mut().clipboard = None; }
                        status(&s, &format!("Вставлено: {}", target.display()));
                        refresh(&s);
                    }
                    Err(e) => status(&s, &format!("Ошибка вставки: {}", e)),
                }
            })
        };
        // Trash selected
        let do_trash: Rc<dyn Fn()> = {
            let s = state.clone();
            Rc::new(move || {
                let sel = s.borrow().selected.clone();
                let Some(p) = sel else { status(&s, "Выберите файл"); return };
                if p.starts_with(trash_dir()) { status(&s, "Файл уже в корзине"); return; }
                match move_to_trash(&p) {
                    Ok(_) => { status(&s, &format!("Перемещено в корзину: {}", p.display())); s.borrow_mut().selected = None; refresh(&s); }
                    Err(e) => status(&s, &format!("Ошибка корзины: {}", e)),
                }
            })
        };
        // Empty trash action
        let do_emptytrash: Rc<dyn Fn()> = {
            let s = state.clone();
            Rc::new(move || {
                let files = trash_dir().join("files");
                let info = trash_dir().join("info");
                let mut n = 0;
                if let Ok(rd) = fs::read_dir(&files) {
                    for e in rd.flatten() {
                        let p = e.path();
                        let ok = if p.is_dir() { fs::remove_dir_all(&p).is_ok() } else { fs::remove_file(&p).is_ok() };
                        if ok { n += 1; }
                    }
                }
                if let Ok(rd) = fs::read_dir(&info) {
                    for e in rd.flatten() { let _ = fs::remove_file(e.path()); }
                }
                status(&s, &format!("Корзина очищена, удалено: {}", n));
                if s.borrow().current.starts_with(trash_dir()) { refresh(&s); }
            })
        };
        // Properties action
        let do_props: Rc<dyn Fn()> = {
            let s = state.clone();
            let w = window.clone();
            Rc::new(move || {
                let sel = s.borrow().selected.clone();
                let Some(p) = sel else { status(&s, "Выберите файл"); return };
                let meta = fs::metadata(&p).ok();
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let typ: String = if p.is_dir() { "Папка".to_string() } else {
                    match p.extension().and_then(|e| e.to_str()) { Some(e) => e.to_uppercase(), None => "Файл".to_string() }
                };
                let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified = meta.as_ref().and_then(|m| m.modified().ok())
                    .map(|t| { let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0); gtk4::glib::DateTime::from_unix_local(secs).ok().and_then(|dt| dt.format("%d.%m.%Y %H:%M:%S").ok().map(|s| s.to_string())).unwrap_or_default() })
                    .unwrap_or_default();
                let hsize = meta.as_ref().map(human_size).unwrap_or_default();
                let perms = meta.as_ref().map(|m| m.permissions()).unwrap_or_else(|| fs::metadata("/").unwrap().permissions());
                let perm_str = format!("{:o}", perms.mode());
                let child = Window::builder().title("Свойства").transient_for(&w).modal(true).default_width(460).build();
                let vb = GtkBox::new(Orientation::Vertical, 8);
                vb.set_margin_top(16); vb.set_margin_bottom(16); vb.set_margin_start(16); vb.set_margin_end(16);
                for (k, v) in [
                    ("Имя", name),
                    ("Путь", p.display().to_string()),
                    ("Тип", typ),
                    ("Размер", format!("{} байт ({})", size, hsize)),
                    ("Изменён", modified),
                    ("Права", perm_str),
                ] {
                    let l = Label::new(Some(&format!("{}: {}", k, v)));
                    l.set_halign(Align::Start);
                    l.set_wrap(true);
                    l.set_max_width_chars(54);
                    vb.append(&l);
                }
                let close = Button::with_label("Закрыть");
                close.set_halign(Align::End);
                vb.append(&close);
                let c = child.clone();
                close.connect_clicked(move |_| c.close());
                child.set_child(Some(&vb));
                child.present();
            })
        };
        // Terminal here action
        let do_term: Rc<dyn Fn()> = {
            let s = state.clone();
            Rc::new(move || {
                let cur = s.borrow().current.clone();
                let _ = Command::new("vterminal").current_dir(&cur).spawn();
            })
        };
        // Right-click context menu
        {
            let ctx = Popover::new();
            ctx.set_parent(&window);
            let vbox = GtkBox::new(Orientation::Vertical, 2);
            vbox.set_margin_top(6); vbox.set_margin_bottom(6); vbox.set_margin_start(6); vbox.set_margin_end(6);
            let make_btn = |label: &str| {
                let b = Button::with_label(label);
                b.add_css_class("flat");
                b.set_halign(Align::Start);
                b
            };
            let b_open = make_btn("Открыть");
            let b_rename = make_btn("Переименовать");
            let b_copy = make_btn("Копировать");
            let b_cut = make_btn("Вырезать");
            let b_paste = make_btn("Вставить");
            let b_trash = make_btn("Удалить");
            let b_props = make_btn("Свойства");
            let b_newfile = make_btn("Новый файл");
            let b_term = make_btn("Терминал здесь");
            let b_newdir = make_btn("Новая папка");
            let b_empty = make_btn("Очистить корзину");
            for b in [&b_open, &b_rename, &b_copy, &b_cut, &b_paste, &b_trash, &b_props, &b_newfile, &b_term, &b_newdir, &b_empty] { vbox.append(b); }
            ctx.set_child(Some(&vbox));

            // wire actions
            {
                let s = state.clone();
                b_open.connect_clicked(move |_| {
                    let sel = s.borrow().selected.clone();
                    if let Some(p) = sel { open_path(&s, p); }
                });
            }
            { let r = do_rename.clone(); b_rename.connect_clicked(move |_| r()); }
            {
                let s = state.clone();
                b_copy.connect_clicked(move |_| {
                    let sel = s.borrow().selected.clone();
                    if let Some(p) = sel { s.borrow_mut().clipboard = Some((p, false)); status(&s, "Скопировано в буфер"); }
                });
            }
            {
                let s = state.clone();
                b_cut.connect_clicked(move |_| {
                    let sel = s.borrow().selected.clone();
                    if let Some(p) = sel { s.borrow_mut().clipboard = Some((p, true)); status(&s, "Вырезано в буфер"); }
                });
            }
            { let p = do_paste.clone(); b_paste.connect_clicked(move |_| p()); }
            { let t = do_trash.clone(); b_trash.connect_clicked(move |_| t()); }
            { let pr = do_props.clone(); b_props.connect_clicked(move |_| pr()); }
            { let nf = do_newfile.clone(); b_newfile.connect_clicked(move |_| nf()); }
            { let tr = do_term.clone(); b_term.connect_clicked(move |_| tr()); }
            {
                let s = state.clone();
                let w = window.clone();
                b_newdir.connect_clicked(move |_| {
                    let cur = s.borrow().current.clone();
                    let s2 = s.clone();
                    prompt(&w, "Новая папка", "Новая папка", move |name| {
                        let target = unique_path(&cur, &name);
                        match fs::create_dir(&target) {
                            Ok(_) => { status(&s2, &format!("Создана папка: {}", target.display())); refresh(&s2); }
                            Err(e) => status(&s2, &format!("Ошибка: {}", e)),
                        }
                    });
                });
            }
            { let et = do_emptytrash.clone(); b_empty.connect_clicked(move |_| et()); }

            let ctx_clone = ctx.clone();
            let attach = |target: &Widget| {
                let gesture = GestureClick::new();
                gesture.set_button(3);
                let pop = ctx_clone.clone();
                gesture.connect_pressed(move |_g, _n, x, y| {
                    pop.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
                    pop.popup();
                });
                target.add_controller(gesture);
            };
            attach(&grid.clone().upcast::<Widget>());
            attach(&list.clone().upcast::<Widget>());
        }

        // Keyboard shortcuts
        {
            let s = state.clone();
            let key = EventControllerKey::new();
            key.set_propagation_phase(gtk4::PropagationPhase::Capture);
            let rename_c = do_rename.clone();
            let trash_c = do_trash.clone();
            let paste_c = do_paste.clone();
            key.connect_key_pressed(move |_, key, _, mods| {
                let ctrl = mods.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
                let shift = mods.contains(gtk4::gdk::ModifierType::SHIFT_MASK);
                if key == Key::F2 { rename_c(); return gtk4::glib::Propagation::Stop; }
                if key == Key::Delete { trash_c(); return gtk4::glib::Propagation::Stop; }
                let ch = key.to_unicode().map(|c| c.to_ascii_lowercase());
                if ctrl && ch == Some('h') {
                    let v = { let mut st = s.borrow_mut(); st.show_hidden = !st.show_hidden; st.show_hidden };
                    if let Ok(st) = s.try_borrow() { if v { st.hidden_btn.add_css_class("suggested-action"); } else { st.hidden_btn.remove_css_class("suggested-action"); } }
                    refresh(&s);
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && shift && ch == Some('n') {
                    let cur = s.borrow().current.clone();
                    let target = unique_path(&cur, "Новая папка");
                    if fs::create_dir(&target).is_ok() { refresh(&s); }
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && ch == Some('c') {
                    let sel = s.borrow().selected.clone();
                    if let Some(p) = sel { s.borrow_mut().clipboard = Some((p, false)); status(&s, "Скопировано"); }
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && ch == Some('x') {
                    let sel = s.borrow().selected.clone();
                    if let Some(p) = sel { s.borrow_mut().clipboard = Some((p, true)); status(&s, "Вырезано"); }
                    return gtk4::glib::Propagation::Stop;
                }
                if ctrl && ch == Some('v') { paste_c(); return gtk4::glib::Propagation::Stop; }
                gtk4::glib::Propagation::Proceed
            });
            window.add_controller(key);
        }

        window.present();
    });
    let _ = app.run();
}

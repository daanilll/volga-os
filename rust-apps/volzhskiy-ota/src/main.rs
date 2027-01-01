use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, Label, Orientation, ScrolledWindow, TextView,
};
use libadwaita as adw;
use adw::prelude::*;
use serde::Deserialize;
use std::cell::RefCell;
use std::fs;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CSS: &str = include_str!("../../sura-theme.css");
const RELEASES_URL: &str = "https://daanilll.github.io/v_ups/releases.json";
const PATCHES_URL: &str = "https://daanilll.github.io/v_ups/patches.json";
const BASE_POOL: &str = "https://daanilll.github.io/v_ups/pool";
const APP_VERSION: &str = "1.0.0";
const AUTO_MARKER: &str = "/var/lib/volga-ota/auto-installed";

#[derive(Deserialize, Clone, Default)]
struct Patch {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    channel: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    package: String,
    #[serde(default = "default_level")]
    level: u8,
}

fn default_level() -> u8 { 2 }

fn level_label(level: u8) -> &'static str {
    match level {
        1 => "Обычный",
        2 => "Стандартное обновление",
        3 => "Не совсем важно",
        4 => "Важно",
        _ => "Срочное",
    }
}

fn is_root() -> bool {
    Command::new("id").arg("-u").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false)
}

fn read_auto_marker() -> Vec<String> {
    fs::read_to_string(AUTO_MARKER).unwrap_or_default()
        .lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

fn mark_auto_installed(id: &str) {
    if id.is_empty() { return; }
    if is_root() {
        let _ = fs::create_dir_all("/var/lib/volga-ota");
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(AUTO_MARKER) {
            let _ = writeln!(f, "{}", id);
        }
    } else {
        let cmd = format!("mkdir -p /var/lib/volga-ota && printf '%s\\n' '{}' >> {}", id.replace('\'', ""), AUTO_MARKER);
        let _ = Command::new("pkexec").args(["sh", "-c", &cmd]).status();
    }
}

fn install_deb_file(file: &str) -> bool {
    let cmd = format!("DEBIAN_FRONTEND=noninteractive dpkg -i '{}'", file.replace('\'', ""));
    let status = if is_root() {
        Command::new("sh").args(["-c", &cmd]).status()
    } else {
        Command::new("pkexec").args(["sh", "-c", &cmd]).status()
    };
    matches!(status, Ok(s) if s.success())
}

fn notify_send(summary: &str, body: &str) {
    if is_root() {
        let passwd = fs::read_to_string("/etc/passwd").unwrap_or_default();
        let mut target: Option<(String, String)> = None;
        for line in passwd.lines() {
            let f: Vec<&str> = line.split(':').collect();
            if f.len() >= 3 {
                if let Ok(uid) = f[2].parse::<u32>() {
                    if uid >= 1000 && uid < 60000 && !f[0].contains("nobody") {
                        target = Some((f[0].to_string(), uid.to_string()));
                        break;
                    }
                }
            }
        }
        if let Some((user, uid)) = target {
            let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string());
            let bus = format!("unix:path=/run/user/{}/bus", uid);
            let _ = Command::new("/usr/sbin/runuser").args([
                "-u", &user, "--", "env", &format!("DISPLAY={}", display),
                &format!("DBUS_SESSION_BUS_ADDRESS={}", bus),
                "/usr/bin/notify-send", "-a", "VolgaOS OTA", "-i", "volzhskiy-ota", summary, body,
            ]).status();
        }
    } else {
        let _ = Command::new("/usr/bin/notify-send").args([
            "-a", "VolgaOS OTA", "-i", "volzhskiy-ota", summary, body,
        ]).status();
    }
}

fn restart_sura_session() {
    let _ = Command::new("sh").args([
        "-c", "pkill -USR1 -f /usr/bin/sura-session || true; pkill -USR1 -x sura-session || true",
    ]).status();
}

fn auto_install() -> i32 {
    let text = match http_get(PATCHES_URL) {
        Ok(t) => t,
        Err(e) => { eprintln!("Не удалось получить patches.json: {}", e); return 1; }
    };
    let mut patches: Vec<Patch> = serde_json::from_str(&text).unwrap_or_default();
    patches.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| b.date.cmp(&a.date)));
    let mut marker = read_auto_marker();
    let mut done: Vec<String> = Vec::new();
    for p in patches.iter().filter(|p| p.level >= 4) {
        let pkg = if p.package.is_empty() { p.name.as_str() } else { p.package.as_str() };
        if pkg.is_empty() || p.version.is_empty() { continue; }
        if marker.iter().any(|m| m == &p.id) { continue; }
        if let Some(inst) = installed_version(pkg) {
            if inst == p.version || version_gt(&inst, &p.version) { continue; }
        }
        let url = format!("{}/universal/{}_{}_amd64.deb", BASE_POOL, pkg, p.version);
        eprintln!("Автоустановка {} {} (уровень {})", pkg, p.version, p.level);
        let bytes = match http_get_bytes(&url) {
            Ok(b) => b,
            Err(e) => { eprintln!("Ошибка скачивания {}: {}", url, e); continue; }
        };
        let file = format!("/tmp/{}_{}_amd64.deb", pkg, p.version);
        if let Err(e) = fs::write(&file, &bytes) {
            eprintln!("Ошибка записи {}: {}", file, e);
            continue;
        }
        if install_deb_file(&file) {
            mark_auto_installed(&p.id);
            marker.push(p.id.clone());
            done.push(format!("{} {}", pkg, p.version));
            if pkg.starts_with("sura") {
                restart_sura_session();
            }
            let _ = fs::remove_file(&file);
        } else {
            eprintln!("Не удалось установить {} {}", pkg, p.version);
        }
    }
    if !done.is_empty() {
        let body = format!("Автоматически установлены важные патчи: {}", done.join(", "));
        notify_send("VolgaOS: обновления установлены", &body);
    }
    0
}

fn http_get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .user_agent("VolzhskiyOTA/1.0 (VolgaOS; Sura UI)")
        .build();
    let resp = agent.get(url).call().map_err(|e| format!("{}", e))?;
    let mut buf = Vec::new();
    resp.into_reader().read_to_end(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

fn http_get(url: &str) -> Result<String, String> {
    let bytes = http_get_bytes(url)?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

fn installed_version(pkg: &str) -> Option<String> {
    Command::new("dpkg-query").args(["-W", "-f=${Version}", pkg]).output().ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn version_gt(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim_start_matches(|c: char| !c.is_ascii_digit())
            .split(|c: char| !c.is_ascii_digit())
            .take_while(|p| !p.is_empty())
            .filter_map(|p| p.parse().ok()).collect()
    };
    let (va, vb) = (parse(a), parse(b));
    for i in 0..va.len().max(vb.len()) {
        let x = va.get(i).copied().unwrap_or(0);
        let y = vb.get(i).copied().unwrap_or(0);
        if x != y { return x > y; }
    }
    false
}

fn append_log(log: &Arc<Mutex<String>>, line: &str) {
    if let Ok(mut l) = log.lock() {
        l.push_str(line);
        if !line.ends_with('\n') { l.push('\n'); }
        if l.len() > 200_000 {
            let cut = l.len() - 160_000;
            let cut = l.char_indices().find(|(i, _)| *i >= cut).map(|(i, _)| i).unwrap_or(0);
            l.drain(..cut);
        }
    }
}

fn run_privileged(log: Arc<Mutex<String>>, label: &'static str) {
    append_log(&log, "$ volga-ota-upgrade (apt-get update && apt-get -y upgrade)");
    std::thread::spawn(move || {
        let child = Command::new("pkexec")
            .arg("/usr/bin/volga-ota-upgrade")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        match child {
            Ok(mut c) => {
                let out = c.stdout.take();
                let err = c.stderr.take();
                let l1 = log.clone();
                let t1 = std::thread::spawn(move || {
                    if let Some(o) = out {
                        for line in BufReader::new(o).lines().map_while(Result::ok) { append_log(&l1, &line); }
                    }
                });
                let l2 = log.clone();
                let t2 = std::thread::spawn(move || {
                    if let Some(e) = err {
                        for line in BufReader::new(e).lines().map_while(Result::ok) { append_log(&l2, &line); }
                    }
                });
                let _ = t1.join();
                let _ = t2.join();
                let code = c.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
                append_log(&log, &format!("=== {}: код выхода {} ===", label, code));
            }
            Err(e) => append_log(&log, &format!("Ошибка запуска {}: {}", label, e)),
        }
    });
}

fn install_patch(pkg: String, version: String, log: Arc<Mutex<String>>) {
    let url = format!("{}/universal/{}_{}_amd64.deb", BASE_POOL, pkg, version);
    append_log(&log, &format!("Скачивание {} ...", url));
    std::thread::spawn(move || {
        match http_get_bytes(&url) {
            Ok(bytes) => {
                let file = format!("/tmp/{}_{}_amd64.deb", pkg, version);
                if let Err(e) = fs::write(&file, &bytes) {
                    append_log(&log, &format!("Ошибка записи {}: {}", file, e));
                    return;
                }
                append_log(&log, &format!("Скачано {} байт -> {}", bytes.len(), file));
                let child = Command::new("pkexec").args(["/usr/bin/volga-ota-install", &file])
                    .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
                if let Ok(mut c) = child {
                    let mut combined = String::new();
                    if let Some(o) = c.stdout.take() {
                        for line in BufReader::new(o).lines().map_while(Result::ok) { combined.push_str(&line); combined.push('\n'); }
                    }
                    if let Some(e) = c.stderr.take() {
                        for line in BufReader::new(e).lines().map_while(Result::ok) { combined.push_str(&line); combined.push('\n'); }
                    }
                    let code = c.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
                    append_log(&log, &combined);
                    if code == 0 && pkg.starts_with("sura") {
                        restart_sura_session();
                        append_log(&log, "Sura UI: оболочка будет перезапущена по SIGUSR1 без закрытия окон.");
                    }
                    append_log(&log, &format!("=== Установка {} завершена, код {} ===", pkg, code));
                }
            }
            Err(e) => append_log(&log, &format!("Ошибка скачивания {}: {}", url, e)),
        }
    });
}

struct Ui {
    status: Label,
    release_card: GtkBox,
    release_lbl: Label,
    release_info: Label,
    patch_box: GtkBox,
    history_view: TextView,
    log_view: TextView,
    log: Arc<Mutex<String>>,
}

fn main() {
    if std::env::args().any(|a| a == "--auto-install") {
        std::process::exit(auto_install());
    }
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.OTA").build();
    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Volzhskiy OTA")
            .default_width(980)
            .default_height(700)
            .decorated(false)
            .build();

        let scroll = ScrolledWindow::new();
        scroll.set_vexpand(true);
        scroll.set_hexpand(true);
        let vbox = GtkBox::new(Orientation::Vertical, 10);
        vbox.set_margin_top(14); vbox.set_margin_bottom(14);
        vbox.set_margin_start(16); vbox.set_margin_end(16);
        scroll.set_child(Some(&vbox));
        window.set_child(Some(&scroll));

        let header = GtkBox::new(Orientation::Horizontal, 10);
        let title = Label::new(Some("Volzhskiy OTA — обновления VolgaOS"));
        title.add_css_class("page-title");
        title.set_hexpand(true);
        title.set_halign(gtk4::Align::Start);
        let btn_check = Button::with_label("Проверить обновления");
        btn_check.add_css_class("suggested-action");
        let btn_upgrade = Button::with_label("Обновить систему");
        header.append(&title); header.append(&btn_check); header.append(&btn_upgrade);
        vbox.append(&header);

        let status = Label::new(Some("Проверка обновлений..."));
        status.add_css_class("muted");
        status.set_halign(gtk4::Align::Start);
        vbox.append(&status);

        // Top release card
        let release_card = GtkBox::new(Orientation::Horizontal, 12);
        release_card.add_css_class("card");
        let rel_text = GtkBox::new(Orientation::Vertical, 3);
        rel_text.set_hexpand(true);
        let release_lbl = Label::new(Some("Обновление системы"));
        release_lbl.add_css_class("section-title");
        release_lbl.set_halign(gtk4::Align::Start);
        let release_info = Label::new(Some("Данные о релизах загружаются..."));
        release_info.set_halign(gtk4::Align::Start);
        release_info.set_wrap(true);
        rel_text.append(&release_lbl); rel_text.append(&release_info);
        let btn_release_update = Button::with_label("Обновить систему до новой версии");
        btn_release_update.add_css_class("suggested-action");
        release_card.append(&rel_text);
        release_card.append(&btn_release_update);
        release_card.set_visible(false);
        vbox.append(&release_card);

        // Patches card
        let patch_card = GtkBox::new(Orientation::Vertical, 8);
        patch_card.add_css_class("card");
        let patch_title = Label::new(Some("Патчи и горячие обновления"));
        patch_title.add_css_class("section-title");
        patch_title.set_halign(gtk4::Align::Start);
        patch_card.append(&patch_title);
        let patch_box = GtkBox::new(Orientation::Vertical, 6);
        patch_card.append(&patch_box);
        vbox.append(&patch_card);

        // History card
        let hist_card = GtkBox::new(Orientation::Vertical, 6);
        hist_card.add_css_class("card");
        let hist_title = Label::new(Some("История обновлений"));
        hist_title.add_css_class("section-title");
        hist_title.set_halign(gtk4::Align::Start);
        hist_card.append(&hist_title);
        let history_view = TextView::new();
        history_view.set_editable(false);
        history_view.set_monospace(true);
        history_view.set_wrap_mode(gtk4::WrapMode::WordChar);
        let hist_scroll = ScrolledWindow::new();
        hist_scroll.set_min_content_height(110);
        hist_scroll.set_child(Some(&history_view));
        hist_card.append(&hist_scroll);
        vbox.append(&hist_card);

        // Live log card
        let log_card = GtkBox::new(Orientation::Vertical, 6);
        log_card.add_css_class("card");
        let log_title = Label::new(Some("Живой журнал apt / установки"));
        log_title.add_css_class("section-title");
        log_title.set_halign(gtk4::Align::Start);
        log_card.append(&log_title);
        let log_view = TextView::new();
        log_view.set_editable(false);
        log_view.set_monospace(true);
        let log_scroll = ScrolledWindow::new();
        log_scroll.set_min_content_height(180);
        log_scroll.set_child(Some(&log_view));
        log_card.append(&log_scroll);
        vbox.append(&log_card);

        let log: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let ui = Rc::new(RefCell::new(Ui {
            status: status.clone(),
            release_card: release_card.clone(),
            release_lbl: release_lbl.clone(),
            release_info: release_info.clone(),
            patch_box: patch_box.clone(),
            history_view: history_view.clone(),
            log_view: log_view.clone(),
            log: log.clone(),
        }));

        // Use a shared fetch result slot exposed to the polling closure
        let fetch_slot: Arc<Mutex<Option<Result<(String, String), String>>>> = Arc::new(Mutex::new(None));
        let fetch_trigger: Rc<dyn Fn()> = {
            let ui = ui.clone();
            let slot = fetch_slot.clone();
            Rc::new(move || {
                if let Ok(st) = ui.try_borrow() { st.status.set_text("Проверка обновлений..."); }
                let slot = slot.clone();
                std::thread::spawn(move || {
                    let rel = http_get(RELEASES_URL);
                    let pat = http_get(PATCHES_URL);
                    let res = match (rel, pat) {
                        (Ok(r), Ok(p)) => Ok((r, p)),
                        (Err(e), _) | (_, Err(e)) => Err(e),
                    };
                    if let Ok(mut s) = slot.lock() { *s = Some(res); }
                });
            })
        };
        {
            let ft = fetch_trigger.clone();
            btn_check.connect_clicked(move |_| ft());
        }

        // Poll fetch slot and update UI
        {
            let ui = ui.clone();
            let slot = fetch_slot.clone();
            let log = log.clone();
            gtk4::glib::timeout_add_local(Duration::from_millis(200), move || {
                let result = { slot.lock().ok().and_then(|mut s| s.take()) };
                let Some(result) = result else { return gtk4::glib::ControlFlow::Continue };
                let Ok((rel_text, pat_text)) = result else {
                    if let Ok(st) = ui.try_borrow() { st.status.set_text("Не удалось проверить обновления (нет сети?)"); }
                    return gtk4::glib::ControlFlow::Continue;
                };
                let releases: Vec<serde_json::Value> = serde_json::from_str(&rel_text).unwrap_or_default();
                let mut patches: Vec<Patch> = serde_json::from_str(&pat_text).unwrap_or_default();
                patches.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| b.date.cmp(&a.date)));
                let auto_marker = read_auto_marker();

                // Collect entries that differ from installed versions
                let mut pending = Vec::new();
                for r in releases.iter().rev() {
                    let name = r.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    let ver = r.get("version").and_then(|v| v.as_str()).unwrap_or("");
                    if name.is_empty() { continue; }
                    let inst = installed_version(name).unwrap_or_default();
                    if inst != ver { pending.push((name.to_string(), ver.to_string(), r.clone())); }
                }
                if let Ok(st) = ui.try_borrow() {
                    if pending.is_empty() {
                        st.status.set_text(&format!("Система обновлена · VolgaOS {} / Sura UI 1.0 Beta", APP_VERSION));
                        st.release_card.set_visible(false);
                    } else {
                        let (name, ver, entry) = &pending[0];
                        let count = pending.len();
                        st.release_card.set_visible(true);
                        st.release_lbl.set_text("Обновить систему до новой версии");
                        let notes = entry.get("notes").and_then(|v| v.as_str()).unwrap_or("");
                        let date = entry.get("date").and_then(|v| v.as_str()).unwrap_or("");
                        st.release_info.set_text(&format!("Доступно обновление: {} {} ({}){}\nВсего доступных пакетов: {}. Нажмите кнопку, чтобы выполнить apt update && apt upgrade.", name, ver, date, if notes.is_empty() { String::new() } else { format!(" — {}", notes) }, count));
                        st.status.set_text(&format!("Найдено обновлений: {}", pending.len()));
                    }

                    // Patch rows
                    while let Some(c) = st.patch_box.first_child() { st.patch_box.remove(&c); }
                    let mut shown = 0;
                    for p in patches.iter() {
                        if shown >= 12 { break; }
                        let name = p.name.as_str();
                        let ver = p.version.as_str();
                        let desc = p.description.as_str();
                        let date = p.date.as_str();
                        let pkg = if p.package.is_empty() { name } else { p.package.as_str() };
                        if name.is_empty() || ver.is_empty() { continue; }
                        let level = p.level.clamp(1, 5);
                        let inst_ver = installed_version(pkg);
                        let installed = inst_ver.as_deref() == Some(ver);
                        let superseded = !installed && inst_ver.as_deref().map(|i| version_gt(i, ver)).unwrap_or(false);
                        let auto_installed = installed && auto_marker.iter().any(|m| m == &p.id);
                        let row = GtkBox::new(Orientation::Horizontal, 8);
                        row.add_css_class("patch-row");
                        if level == 4 { row.add_css_class("patch-important"); }
                        if level == 5 { row.add_css_class("patch-urgent"); }
                        let badge = Label::new(Some(level_label(level)));
                        badge.add_css_class("level-badge");
                        badge.add_css_class(&format!("level-{}", level));
                        badge.set_valign(gtk4::Align::Start);
                        badge.set_tooltip_text(Some(&format!("Уровень важности {}", level)));
                        let cb = GtkBox::new(Orientation::Vertical, 1);
                        cb.set_hexpand(true);
                        let l1 = Label::new(Some(&format!("{} {}", name, ver)));
                        l1.set_halign(gtk4::Align::Start);
                        l1.add_css_class("accent");
                        let mut meta = format!("{} · {}", date, desc);
                        if pkg.starts_with("sura") {
                            meta.push_str(" · горячее обновление Sura UI без перезагрузки");
                        }
                        if level >= 4 && !installed {
                            meta.push_str(" · устанавливается автоматически");
                        }
                        let l2 = Label::new(Some(&meta));
                        l2.set_halign(gtk4::Align::Start);
                        l2.add_css_class("muted");
                        l2.set_wrap(true);
                        cb.append(&l1); cb.append(&l2);
                        row.append(&badge);
                        row.append(&cb);
                        if installed || superseded {
                            let st_lbl = Label::new(Some(if auto_installed {
                                "Установлено автоматически"
                            } else if superseded {
                                "Установлена более новая версия"
                            } else {
                                "Установлено"
                            }));
                            st_lbl.add_css_class(if auto_installed { "auto-status" } else { "installed-status" });
                            row.append(&st_lbl);
                        } else {
                            let b = Button::with_label("Установить патч");
                            let pkg_c = pkg.to_string();
                            let ver_c = ver.to_string();
                            let log_c = log.clone();
                            b.connect_clicked(move |_| install_patch(pkg_c.clone(), ver_c.clone(), log_c.clone()));
                            row.append(&b);
                        }
                        st.patch_box.append(&row);
                        shown += 1;
                    }
                    if shown == 0 {
                        let l = Label::new(Some("Доступных патчей пока нет"));
                        l.set_halign(gtk4::Align::Start);
                        l.add_css_class("muted");
                        st.patch_box.append(&l);
                    }

                    // History
                    let mut hist = String::new();
                    hist.push_str("=== Релизы (lada) ===\n");
                    for r in releases.iter().rev().take(12) {
                        hist.push_str(&format!("{}  {:<18} {:<10}  {}\n",
                            r.get("date").and_then(|v| v.as_str()).unwrap_or(""),
                            r.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                            r.get("version").and_then(|v| v.as_str()).unwrap_or(""),
                            r.get("notes").and_then(|v| v.as_str()).unwrap_or("")));
                    }
                    hist.push_str("\n=== Патчи (universal) ===\n");
                    for p in patches.iter().take(12) {
                        hist.push_str(&format!("{}  {:<18} {:<10}  [{}] {}\n",
                            p.date, p.name, p.version, level_label(p.level.clamp(1, 5)), p.description));
                    }
                    if releases.is_empty() && patches.is_empty() { hist.push_str("Записей нет\n"); }
                    st.history_view.buffer().set_text(&hist);
                }
                gtk4::glib::ControlFlow::Continue
            });
        }

        // Update buttons -> apt live log
        {
            let log = log.clone();
            btn_upgrade.connect_clicked(move |_| {
                append_log(&log, "Запуск полного обновления системы...");
                run_privileged(log.clone(), "apt upgrade");
            });
        }
        {
            let log = log.clone();
            btn_release_update.connect_clicked(move |_| {
                append_log(&log, "Запуск обновления до нового релиза...");
                run_privileged(log.clone(), "apt upgrade");
            });
        }

        // Live log poll
        {
            let ui = ui.clone();
            let log = log.clone();
            gtk4::glib::timeout_add_local(Duration::from_millis(250), move || {
                let text = log.lock().map(|l| l.clone()).unwrap_or_default();
                if let Ok(st) = ui.try_borrow() {
                    let cur = {
                        let b = st.log_view.buffer();
                        let (s, e) = b.bounds();
                        b.text(&s, &e, false).to_string()
                    };
                    if cur != text {
                        st.log_view.buffer().set_text(&text);
                        let mut end = st.log_view.buffer().end_iter();
                        st.log_view.scroll_to_iter(&mut end, 0.0, false, 0.0, 0.0);
                    }
                }
                gtk4::glib::ControlFlow::Continue
            });
        }

        window.present();
        // Auto-check updates on open
        let ft = fetch_trigger.clone();
        gtk4::glib::timeout_add_local_once(Duration::from_millis(300), move || ft());
    });
    let _ = app.run();
}

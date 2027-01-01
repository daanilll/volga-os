use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, ComboBoxText, Entry, Label, ListBox, ListBoxRow,
    Orientation, ProgressBar, ScrolledWindow, TextView,
};
use libadwaita as adw;
use adw::prelude::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::process::Command;
use std::rc::Rc;
use std::time::Instant;

const CSS: &str = include_str!("../../sura-theme.css");

#[derive(Clone)]
struct CpuSample { total: u64, idle: u64 }

fn read_cpu_lines() -> HashMap<String, CpuSample> {
    let mut map = HashMap::new();
    if let Ok(s) = fs::read_to_string("/proc/stat") {
        for line in s.lines() {
            if !line.starts_with("cpu") { continue; }
            let mut it = line.split_whitespace();
            let key = it.next().unwrap_or("").to_string();
            let nums: Vec<u64> = it.filter_map(|x| x.parse().ok()).collect();
            if nums.len() < 4 { continue; }
            let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
            let total: u64 = nums.iter().sum();
            map.insert(key, CpuSample { total, idle });
        }
    }
    map
}

fn pct(prev: &CpuSample, cur: &CpuSample) -> f64 {
    let dt = cur.total.saturating_sub(prev.total) as f64;
    let di = cur.idle.saturating_sub(prev.idle) as f64;
    if dt > 0.0 { ((dt - di) / dt).clamp(0.0, 1.0) } else { 0.0 }
}

fn read_mem() -> (u64, u64, u64, u64) {
    let s = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total = 0u64; let mut avail = 0u64; let mut stotal = 0u64; let mut sfree = 0u64;
    for line in s.lines() {
        let mut it = line.split_whitespace();
        let k = it.next().unwrap_or("");
        let v = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        match k {
            "MemTotal:" => total = v,
            "MemAvailable:" => avail = v,
            "SwapTotal:" => stotal = v,
            "SwapFree:" => sfree = v,
            _ => {}
        }
    }
    (total, avail, stotal, sfree)
}

fn read_net_bytes() -> (u64, u64) {
    let mut rx = 0u64; let mut tx = 0u64;
    if let Ok(s) = fs::read_to_string("/proc/net/dev") {
        for line in s.lines().skip(2) {
            if let Some((_, rest)) = line.split_once(':') {
                let nums: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if nums.len() >= 9 { rx += nums[0]; tx += nums[8]; }
            }
        }
    }
    (rx, tx)
}

fn read_disk_sectors() -> u64 {
    let mut total = 0u64;
    if let Ok(s) = fs::read_to_string("/proc/diskstats") {
        for line in s.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() > 9 {
                let name = p[2];
                if name.starts_with("sd") || name.starts_with("vd") || name.starts_with("nvme") || name.starts_with("mmcblk") {
                    let r: u64 = p[5].parse().unwrap_or(0);
                    let w: u64 = p[9].parse().unwrap_or(0);
                    total += r + w;
                }
            }
        }
    }
    total
}

fn read_uptime() -> String {
    let s = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let secs: f64 = s.split_whitespace().next().and_then(|x| x.parse().ok()).unwrap_or(0.0);
    let d = (secs / 86400.0) as u64;
    let h = ((secs % 86400.0) / 3600.0) as u64;
    let m = ((secs % 3600.0) / 60.0) as u64;
    if d > 0 { format!("{} д {} ч {} мин", d, h, m) } else { format!("{} ч {} мин", h, m) }
}

fn read_temps() -> Vec<(String, f64)> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir("/sys/class/thermal") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with("thermal_zone") { continue; }
            let p = e.path();
            if let Ok(t) = fs::read_to_string(p.join("temp")) {
                if let Ok(v) = t.trim().parse::<f64>() {
                    let ty = fs::read_to_string(p.join("type")).unwrap_or_default();
                    out.push((format!("{} ({})", ty.trim(), n), v / 1000.0));
                }
            }
        }
    }
    if let Ok(rd) = fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() {
            let p = e.path();
            let name = fs::read_to_string(p.join("name")).unwrap_or_default();
            if let Ok(files) = fs::read_dir(&p) {
                for f in files.flatten() {
                    let fnm = f.file_name().to_string_lossy().to_string();
                    if fnm.starts_with("temp") && fnm.ends_with("_input") {
                        if let Ok(t) = fs::read_to_string(f.path()) {
                            if let Ok(v) = t.trim().parse::<f64>() {
                                out.push((format!("{} {}", name.trim(), fnm), v / 1000.0));
                            }
                        }
                    }
                }
            }
        }
    }
    out.truncate(12);
    out
}

fn read_mounts() -> String {
    let mut s = sh("df -h -x tmpfs -x devtmpfs -x squashfs 2>/dev/null | head -30");
    s.push_str("\n--- lsblk ---\n");
    s.push_str(&sh("lsblk -o NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT 2>/dev/null | head -40"));
    s
}

fn sh(cmd: &str) -> String {
    Command::new("sh").args(["-c", cmd]).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

#[derive(Clone)]
struct ProcInfo { pid: u32, name: String, ticks: u64, rss_kb: u64, cpu: f64 }

fn scan_procs(prev: &HashMap<u32, (u64, Instant)>) -> (Vec<ProcInfo>, HashMap<u32, u64>) {
    let now = Instant::now();
    let mut out = Vec::new();
    let mut raw = HashMap::new();
    if let Ok(rd) = fs::read_dir("/proc") {
        for e in rd.flatten() {
            let pid: u32 = match e.file_name().to_string_lossy().parse() { Ok(p) => p, Err(_) => continue };
            let stat = match fs::read_to_string(e.path().join("stat")) { Ok(s) => s, Err(_) => continue };
            let (Some(lp), Some(rp)) = (stat.find('('), stat.rfind(')')) else { continue };
            let name = stat[lp + 1..rp].to_string();
            let rest: Vec<&str> = stat[rp + 1..].split_whitespace().collect();
            if rest.len() < 20 { continue; }
            let utime: u64 = rest.get(11).and_then(|x| x.parse().ok()).unwrap_or(0);
            let stime: u64 = rest.get(12).and_then(|x| x.parse().ok()).unwrap_or(0);
            let rss_pages: u64 = rest.get(21).and_then(|x| x.parse().ok()).unwrap_or(0);
            let ticks = utime + stime;
            let cpu = match prev.get(&pid) {
                Some((pt, pi)) => {
                    let dt = now.duration_since(*pi).as_secs_f64().max(0.05);
                    ((ticks.saturating_sub(*pt) as f64 / 100.0) / dt * 100.0).clamp(0.0, 999.0)
                }
                None => 0.0,
            };
            raw.insert(pid, ticks);
            out.push(ProcInfo { pid, name, ticks, rss_kb: rss_pages * 4, cpu });
        }
    }
    (out, raw)
}

fn main() {
    adw::init().ok();
    let app = Application::builder().application_id("org.volgaos.Monitor").build();
    app.connect_activate(|app| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(&display, &provider, gtk4::STYLE_PROVIDER_PRIORITY_USER);
        }
        let _ = adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

        let window = ApplicationWindow::builder()
            .application(app)
            .title("Monitor")
            .default_width(980)
            .default_height(680)
            .decorated(false)
            .build();

        let root = GtkBox::new(Orientation::Vertical, 0);
        let stack = adw::ViewStack::new();
        stack.set_vexpand(true);
        stack.set_hexpand(true);

        let switcher = adw::ViewSwitcher::new();
        switcher.set_stack(Some(&stack));
        switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
        switcher.set_halign(gtk4::Align::Center);
        switcher.set_margin_top(6);
        switcher.set_margin_bottom(6);
        root.append(&switcher);
        root.append(&stack);

        // ---------------- Resources page ----------------
        let res_scroll = ScrolledWindow::new();
        let res_box = GtkBox::new(Orientation::Vertical, 10);
        res_box.set_margin_top(12); res_box.set_margin_bottom(12);
        res_box.set_margin_start(14); res_box.set_margin_end(14);
        res_scroll.set_child(Some(&res_box));

        let cpu_title = Label::new(Some("Процессор: 0%"));
        cpu_title.add_css_class("section-title");
        cpu_title.set_halign(gtk4::Align::Start);
        res_box.append(&cpu_title);
        let overall_bar = ProgressBar::new();
        res_box.append(&overall_bar);
        let cores_card = GtkBox::new(Orientation::Vertical, 4);
        cores_card.add_css_class("card");
        res_box.append(&cores_card);
        let ncores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
        let mut core_bars = Vec::new();
        let mut core_lbls = Vec::new();
        for i in 0..ncores {
            let row = GtkBox::new(Orientation::Horizontal, 8);
            let l = Label::new(Some(&format!("Ядро {}", i)));
            l.set_width_chars(8);
            l.set_halign(gtk4::Align::Start);
            let b = ProgressBar::new();
            b.set_hexpand(true);
            let p = Label::new(Some("0%"));
            p.set_width_chars(5);
            row.append(&l); row.append(&b); row.append(&p);
            cores_card.append(&row);
            core_bars.push(b); core_lbls.push(p);
        }

        let mem_title = Label::new(Some("Память: —"));
        mem_title.add_css_class("section-title");
        mem_title.set_halign(gtk4::Align::Start);
        res_box.append(&mem_title);
        let mem_bar = ProgressBar::new();
        let swap_lbl = Label::new(Some("Swap: —"));
        swap_lbl.set_halign(gtk4::Align::Start);
        let swap_bar = ProgressBar::new();
        res_box.append(&mem_bar); res_box.append(&swap_lbl); res_box.append(&swap_bar);
        let net_lbl = Label::new(Some("Сеть: ↓ 0 КБ/с  ↑ 0 КБ/с"));
        net_lbl.set_halign(gtk4::Align::Start);
        let disk_lbl = Label::new(Some("Диск: чтение 0 МБ/с  запись 0 МБ/с"));
        disk_lbl.set_halign(gtk4::Align::Start);
        let fs_bar = ProgressBar::new();
        let fs_lbl = Label::new(Some("Корень /: —"));
        fs_lbl.set_halign(gtk4::Align::Start);
        res_box.append(&net_lbl); res_box.append(&disk_lbl); res_box.append(&fs_lbl); res_box.append(&fs_bar);

        stack.add_titled(&res_scroll, Some("res"), "Ресурсы");

        // ---------------- Processes page ----------------
        let proc_box = GtkBox::new(Orientation::Vertical, 8);
        proc_box.set_margin_top(10); proc_box.set_margin_bottom(10);
        proc_box.set_margin_start(14); proc_box.set_margin_end(14);
        let proc_toolbar = GtkBox::new(Orientation::Horizontal, 6);
        let proc_search = Entry::new();
        proc_search.set_placeholder_text(Some("Поиск процесса..."));
        proc_search.set_hexpand(true);
        let proc_sort = ComboBoxText::new();
        proc_sort.append_text("По CPU");
        proc_sort.append_text("По RAM");
        proc_sort.append_text("По имени");
        proc_sort.set_active(Some(0));
        let btn_term = Button::with_label("Завершить");
        let btn_kill = Button::with_label("Принудительно убить");
        btn_kill.add_css_class("destructive-action");
        let btn_refresh = Button::with_label("Обновить");
        proc_toolbar.append(&proc_search); proc_toolbar.append(&proc_sort);
        proc_toolbar.append(&btn_refresh); proc_toolbar.append(&btn_term); proc_toolbar.append(&btn_kill);
        proc_box.append(&proc_toolbar);
        let proc_status = Label::new(Some("Выберите процесс"));
        proc_status.set_halign(gtk4::Align::Start);
        proc_status.add_css_class("muted");
        proc_box.append(&proc_status);
        let proc_scroll = ScrolledWindow::new();
        proc_scroll.set_vexpand(true);
        let proc_list = ListBox::new();
        proc_list.set_selection_mode(gtk4::SelectionMode::Single);
        proc_scroll.set_child(Some(&proc_list));
        proc_box.append(&proc_scroll);
        stack.add_titled(&proc_box, Some("proc"), "Процессы");

        // ---------------- System & disks page ----------------
        let sys_scroll = ScrolledWindow::new();
        let sys_box = GtkBox::new(Orientation::Vertical, 8);
        sys_box.set_margin_top(12); sys_box.set_margin_bottom(12);
        sys_box.set_margin_start(14); sys_box.set_margin_end(14);
        let up_lbl = Label::new(Some("Uptime: —"));
        up_lbl.add_css_class("section-title");
        up_lbl.set_halign(gtk4::Align::Start);
        let temp_view = TextView::new();
        temp_view.set_editable(false); temp_view.set_monospace(true);
        let temp_scroll = ScrolledWindow::new(); temp_scroll.set_min_content_height(110); temp_scroll.set_child(Some(&temp_view));
        let mounts_view = TextView::new();
        mounts_view.set_editable(false); mounts_view.set_monospace(true);
        let mounts_scroll = ScrolledWindow::new(); mounts_scroll.set_vexpand(true); mounts_scroll.set_child(Some(&mounts_view));
        sys_box.append(&up_lbl);
        let t_lbl = Label::new(Some("Температуры датчиков")); t_lbl.set_halign(gtk4::Align::Start); t_lbl.add_css_class("section-title"); sys_box.append(&t_lbl);
        sys_box.append(&temp_scroll);
        let d_lbl = Label::new(Some("Разделы и диски")); d_lbl.set_halign(gtk4::Align::Start); d_lbl.add_css_class("section-title"); sys_box.append(&d_lbl);
        sys_box.append(&mounts_scroll);
        sys_scroll.set_child(Some(&sys_box));
        stack.add_titled(&sys_scroll, Some("sys"), "Система и диски");

        window.set_child(Some(&root));

        // Shared state for sampling
        let prev_cpu = Rc::new(RefCell::new(read_cpu_lines()));
        let prev_net = Rc::new(RefCell::new((read_net_bytes(), Instant::now())));
        let prev_disk = Rc::new(RefCell::new((read_disk_sectors(), Instant::now())));
        let prev_proc: Rc<RefCell<HashMap<u32, (u64, Instant)>>> = Rc::new(RefCell::new(HashMap::new()));

        // Resources tick (1 s)
        {
            let pc = prev_cpu.clone();
            let pn = prev_net.clone();
            let pd = prev_disk.clone();
            let cb = core_bars.clone();
            let cl = core_lbls.clone();
            let tt = cpu_title.clone();
            let ob = overall_bar.clone();
            let mt = mem_title.clone();
            let mb = mem_bar.clone();
            let sl = swap_lbl.clone();
            let sb = swap_bar.clone();
            let nl = net_lbl.clone();
            let dl = disk_lbl.clone();
            let fsl = fs_lbl.clone();
            let fsb = fs_bar.clone();
            gtk4::glib::timeout_add_seconds_local(1, move || {
                let cur = read_cpu_lines();
                {
                    let mut p = pc.borrow_mut();
                    if let (Some(a), Some(b)) = (p.get("cpu"), cur.get("cpu")) {
                        let v = pct(a, b);
                        ob.set_fraction(v);
                        tt.set_text(&format!("Процессор: {:.0}%", v * 100.0));
                    }
                    for i in 0..cb.len() {
                        let key = format!("cpu{}", i);
                        if let (Some(a), Some(b)) = (p.get(&key), cur.get(&key)) {
                            let v = pct(a, b);
                            cb[i].set_fraction(v);
                            cl[i].set_text(&format!("{:.0}%", v * 100.0));
                        }
                    }
                    *p = cur;
                }
                let (total, avail, stotal, sfree) = read_mem();
                let used = total.saturating_sub(avail);
                mb.set_fraction(if total > 0 { used as f64 / total as f64 } else { 0.0 });
                mt.set_text(&format!("Память: {} / {} МБ ({}%)", used / 1024, total / 1024, if total > 0 { used * 100 / total } else { 0 }));
                let sused = stotal.saturating_sub(sfree);
                sb.set_fraction(if stotal > 0 { sused as f64 / stotal as f64 } else { 0.0 });
                sl.set_text(&format!("Swap: {} / {} МБ", sused / 1024, stotal / 1024));
                let (nb, now) = (read_net_bytes(), Instant::now());
                {
                    let mut prev = pn.borrow_mut();
                    let (prx, ptx) = prev.0;
                    let dt = now.duration_since(prev.1).as_secs_f64().max(0.1);
                    let rx = ((nb.0.saturating_sub(prx)) as f64 / dt) as u64;
                    let tx = ((nb.1.saturating_sub(ptx)) as f64 / dt) as u64;
                    *prev = (nb, now);
                    nl.set_text(&format!("Сеть: ↓ {} КБ/с  ↑ {} КБ/с", rx / 1024, tx / 1024));
                }
                let (ds, now2) = (read_disk_sectors(), Instant::now());
                {
                    let mut prev = pd.borrow_mut();
                    let dt = now2.duration_since(prev.1).as_secs_f64().max(0.1);
                    let bytes = ds.saturating_sub(prev.0) as f64 * 512.0;
                    *prev = (ds, now2);
                    dl.set_text(&format!("Диск: {:.2} МБ/с", bytes / dt / 1_048_576.0));
                }
                let dfout = sh("df -P / | tail -1 | awk '{print $5}'");
                let p = dfout.trim().trim_end_matches('%').parse::<f64>().unwrap_or(0.0) / 100.0;
                fsb.set_fraction(p);
                fsl.set_text(&format!("Корень /: {:.0}%", p * 100.0));
                gtk4::glib::ControlFlow::Continue
            });
        }

        // Process list refresh
        let refresh_procs: Rc<dyn Fn()> = {
            let list = proc_list.clone();
            let search = proc_search.clone();
            let sort = proc_sort.clone();
            let prev = prev_proc.clone();
            let status = proc_status.clone();
            Rc::new(move || {
                let (mut procs, raw) = scan_procs(&prev.borrow());
                *prev.borrow_mut() = raw.into_iter().map(|(k, v)| (k, (v, Instant::now()))).collect();
                let q = search.text().to_string().to_lowercase();
                if !q.is_empty() {
                    procs.retain(|p| p.name.to_lowercase().contains(&q) || p.pid.to_string().contains(&q));
                }
                match sort.active() {
                    Some(1) => procs.sort_by(|a, b| b.rss_kb.cmp(&a.rss_kb)),
                    Some(2) => procs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
                    _ => procs.sort_by(|a, b| b.cpu.partial_cmp(&a.cpu).unwrap_or(std::cmp::Ordering::Equal)),
                }
                procs.truncate(220);
                while let Some(c) = list.first_child() { list.remove(&c); }
                for p in &procs {
                    let row = ListBoxRow::new();
                    let lbl = Label::new(Some(&format!("{:>6}  {:<20}  CPU {:>5.1}%  RAM {:>7} КБ", p.pid, p.name, p.cpu, p.rss_kb)));
                    lbl.set_halign(gtk4::Align::Start);
                    lbl.set_margin_start(6);
                    row.set_child(Some(&lbl));
                    row.set_widget_name(&p.pid.to_string());
                    list.append(&row);
                }
                status.set_text(&format!("Процессов: {}", procs.len()));
            })
        };
        refresh_procs();
        {
            let rp = refresh_procs.clone();
            gtk4::glib::timeout_add_seconds_local(2, move || { rp(); gtk4::glib::ControlFlow::Continue });
        }
        {
            let rp = refresh_procs.clone();
            btn_refresh.connect_clicked(move |_| rp());
        }
        {
            let rp = refresh_procs.clone();
            proc_search.connect_changed(move |_| rp());
        }
        {
            let rp = refresh_procs.clone();
            proc_sort.connect_changed(move |_| rp());
        }

        // Kill selected
        for (btn, sig) in [(btn_term, "-15"), (btn_kill, "-9")] {
            let list = proc_list.clone();
            let status = proc_status.clone();
            let sig = sig.to_string();
            btn.connect_clicked(move |_| {
                if let Some(row) = list.selected_row() {
                    let pid = row.widget_name().to_string();
                    if let Ok(p) = pid.parse::<i32>() {
                        if p > 1 {
                            let out = Command::new("kill").args([&sig, &pid]).output();
                            match out {
                                Ok(o) if o.status.success() => status.set_text(&format!("Сигнал {} отправлен PID {}", sig, p)),
                                Ok(o) => status.set_text(&format!("Ошибка: {}", String::from_utf8_lossy(&o.stderr).trim())),
                                Err(e) => status.set_text(&format!("Ошибка: {}", e)),
                            }
                        }
                    }
                } else {
                    status.set_text("Сначала выберите процесс в списке");
                }
            });
        }

        // System page tick
        {
            let u = up_lbl.clone();
            let tv = temp_view.clone();
            let mv = mounts_view.clone();
            gtk4::glib::timeout_add_seconds_local(2, move || {
                u.set_text(&format!("Uptime: {}", read_uptime()));
                let temps = read_temps();
                if temps.is_empty() {
                    tv.buffer().set_text("Датчики температуры не найдены");
                } else {
                    let s: String = temps.iter().map(|(n, v)| format!("{:<28} {:>5.1} °C\n", n, v)).collect();
                    tv.buffer().set_text(&s);
                }
                mv.buffer().set_text(&read_mounts());
                gtk4::glib::ControlFlow::Continue
            });
        }

        window.present();
        stack.set_visible_child_name("res");
    });
    let _ = app.run();
}

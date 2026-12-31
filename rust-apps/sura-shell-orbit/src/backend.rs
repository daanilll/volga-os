use serde_json::json;
use std::fs;
use std::path::Path;

pub fn resolve_icon(name: &str) -> String {
    if name.contains('/') {
        if Path::new(name).exists() {
            return name.to_string();
        }
        return name.to_string();
    }
    let sizes = ["scalable", "128x128", "96x96", "64x64", "48x48", "32x32", "24x24", "22x22", "16x16"];
    let exts = ["svg", "png", "xpm"];
    let mut roots = vec!["/usr/share/pixmaps".to_string()];
    if let Ok(entries) = fs::read_dir("/usr/share/icons") {
        for e in entries.flatten() {
            roots.push(format!("/usr/share/icons/{}", e.file_name().to_string_lossy()));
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
        let p = format!("/usr/share/pixmaps/{}.{}", name, ext);
        if Path::new(&p).exists() {
            return p;
        }
    }
    name.to_string()
}

fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/root".to_string())
}

pub fn desktop_json() -> String {
    let items = vec![
        ("install", "Install VolgaOS", "calamares", "calamares"),
        ("terminal", "VTerminal", "vterminal", "/usr/bin/vterminal"),
        ("settings", "Settings", "volga-settings", "/usr/bin/volga-settings"),
        ("firefox", "Firefox", "firefox", "/usr/bin/firefox"),
        ("files", "Files", "system-file-manager", "/usr/bin/nautilus"),
        ("trash", "Trash", "user-trash", ""),
    ];
    let mut arr = Vec::new();
    for (id, label, icon, path) in items {
        let icon_path = resolve_icon(icon);
        let icon_url = if icon_path.starts_with('/') {
            format!("file://{}", icon_path)
        } else {
            String::new()
        };
        arr.push(json!({
            "id": id,
            "label": label,
            "icon": icon_url,
            "path": path,
        }));
    }
    serde_json::to_string(&arr).unwrap_or_else(|_| "[]".to_string())
}

pub fn apps_json() -> String {
    let mut apps = Vec::new();
    let mut dirs = vec!["/usr/share/applications".to_string()];
    dirs.push(format!("{}/.local/share/applications", home_dir()));
    for dir in dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let path = e.path();
                if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                    continue;
                }
                if let Ok(content) = fs::read_to_string(&path) {
                    parse_desktop(&content, &mut apps);
                }
            }
        }
    }
    // filter system utils
    apps.retain(|a: &serde_json::Value| {
        let name = a.get("nameEn").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
        let exec = a.get("exec").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
        !name.contains("picom") && !exec.contains("picom")
            && !name.contains("xterm") && !exec.contains("xterm")
    });
    apps.sort_by(|a, b| {
        let an = a.get("nameEn").and_then(|x| x.as_str()).unwrap_or("");
        let bn = b.get("nameEn").and_then(|x| x.as_str()).unwrap_or("");
        an.to_lowercase().cmp(&bn.to_lowercase())
    });
    serde_json::to_string(&apps).unwrap_or_else(|_| "[]".to_string())
}

fn parse_desktop(content: &str, apps: &mut Vec<serde_json::Value>) {
    let mut in_entry = false;
    let mut name = String::new();
    let mut name_ru = String::new();
    let mut name_en = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut categories = String::new();
    let mut nodisplay = false;
    for line in content.lines() {
        let line = line.trim();
        if line == "[Desktop Entry]" {
            in_entry = true;
            continue;
        }
        if line.starts_with('[') {
            in_entry = false;
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name[ru]=") {
            name_ru = v.to_string();
        } else if let Some(v) = line.strip_prefix("Name[en]=") {
            name_en = v.to_string();
        } else if let Some(v) = line.strip_prefix("Name=") {
            if name.is_empty() {
                name = v.to_string();
            }
        } else if let Some(v) = line.strip_prefix("Icon=") {
            icon = v.to_string();
        } else if let Some(v) = line.strip_prefix("Exec=") {
            exec = v.to_string();
        } else if let Some(v) = line.strip_prefix("Categories=") {
            categories = v.to_string();
        } else if let Some(v) = line.strip_prefix("NoDisplay=") {
            if v.to_lowercase() == "true" {
                nodisplay = true;
            }
        }
    }
    if nodisplay || exec.is_empty() {
        return;
    }
    if name_ru.is_empty() {
        name_ru = name.clone();
    }
    if name_en.is_empty() {
        name_en = name.clone();
    }
    if name_en.is_empty() {
        name_en = name_ru.clone();
    }
    if name_ru.is_empty() {
        name_ru = name_en.clone();
    }
    let icon_path = resolve_icon(if icon.is_empty() {
        "application-x-executable"
    } else {
        &icon
    });
    let icon_url = if icon_path.starts_with('/') {
        format!("file://{}", icon_path)
    } else {
        String::new()
    };
    apps.push(json!({
        "nameRu": name_ru,
        "nameEn": name_en,
        "icon": icon_url,
        "exec": exec,
        "categories": categories,
    }));
}

pub fn battery_info() -> String {
    battery_json()
}

pub fn battery_json() -> String {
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
    json!({"percent": percent, "charging": charging, "found": found}).to_string()
}

use gdk::RGBA;
use gtk::prelude::*;
use gtk::{Window, WindowType};
use javascriptcore::ValueExt;
use std::fs;
use std::path::Path;
use std::process::Command;
use webkit2gtk::{
    SettingsExt, UserContentManager, UserContentManagerExt, WebView, WebViewExt,
};

mod backend;
fn dirs_home() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/root".to_string())
}
use backend::{
    apps_json, battery_json, clean_exec, desktop_json, focus_window, minimize_window,
    newyear_enabled, pinned_json, save_pinned, set_desktop, system_info_json, windows_json,
};

fn run_js(webview: &WebView, script: &str) {
    let _ = webview.run_javascript(script, None::<&webkit2gtk::gio::Cancellable>, |_| {});
}

fn call_js_json(webview: &WebView, func: &str, json: &str) {
    let script = format!("window.{} && window.{}({});", func, func, json);
    run_js(webview, &script);
}

fn main() {
    gtk::init().expect("gtk init");

    let ucm = UserContentManager::new();
    ucm.register_script_message_handler("sura");

    let webview = WebView::with_user_content_manager(&ucm);
    // The window is opaque and draws its own space wallpaper, so the HUD has no
    // black square behind it even without a compositor.
    webview.set_background_color(&RGBA::new(0.027, 0.043, 0.071, 1.0));
    if let Some(settings) = WebViewExt::settings(&webview) {
        settings.set_allow_file_access_from_file_urls(true);
        settings.set_allow_universal_access_from_file_urls(true);
    }

    let css = include_str!("../assets/style.css");
    let js = include_str!("../assets/app.js");
    let html = include_str!("../assets/index.html");

    let apps = apps_json();
    let desktop = desktop_json();
    let battery = battery_json();
    let pinned = pinned_json();
    let system = system_info_json();
    let windows = windows_json();
    let newyear = newyear_enabled();

    let full_html = html
        .replace("{{STYLE}}", css)
        .replace("{{APPS_JSON}}", &apps)
        .replace("{{DESKTOP_JSON}}", &desktop)
        .replace("{{BATTERY_JSON}}", &battery)
        .replace("{{PINNED_JSON}}", &pinned)
        .replace("{{SYSTEM_JSON}}", &system)
        .replace("{{WINDOWS_JSON}}", &windows)
        .replace("{{NEWYEAR}}", if newyear { "true" } else { "false" })
        .replace("{{SCRIPT}}", js);

    // A file:// base URI lets the page load local app icons from /usr/share.
    webview.load_html(&full_html, Some("file:///"));

    let window = Window::new(WindowType::Toplevel);
    window.set_title("sura-desktop");
    window.set_decorated(false);
    window.set_app_paintable(false);
    window.set_type_hint(gdk::WindowTypeHint::Desktop);
    window.set_skip_taskbar_hint(true);
    window.set_skip_pager_hint(true);
    window.set_keep_below(true);
    window.set_accept_focus(false);
    window.set_focus_on_map(false);

    window.add(&webview);

    let webview_cb = webview.clone();
    ucm.connect_script_message_received(Some("sura"), move |_ucm, js_result| {
        if let Some(val) = js_result.js_value() {
            let msg = val.to_str().to_string();
            handle_message(&webview_cb, &msg);
        }
    });

    window.set_default_size(1280, 800);
    window.move_(0, 0);
    window.show_all();
    window.fullscreen();

    // Sura WM grabs the Super key and writes this flag file on a short press.
    let wv_toggle = webview.clone();
    glib::timeout_add_local(std::time::Duration::from_millis(140), move || {
        let flag = "/tmp/sura-shell-toggle";
        if Path::new(flag).exists() {
            let _ = fs::remove_file(flag);
            run_js(
                &wv_toggle,
                "window.suraToggleLauncher && window.suraToggleLauncher();",
            );
        }
        glib::ControlFlow::Continue
    });

    gtk::main();
}

fn handle_message(webview: &WebView, msg: &str) {
    let v: serde_json::Value = serde_json::from_str(msg).unwrap_or_default();
    let cmd = v.get("cmd").and_then(|x| x.as_str()).unwrap_or("");
    match cmd {
        "launch" => {
            if let Some(exec) = v.get("exec").and_then(|x| x.as_str()) {
                let cmdline = clean_exec(exec);
                if !cmdline.is_empty() {
                    let _ = Command::new("sh").arg("-c").arg(cmdline).spawn();
                }
            }
        }
        "setPinned" => {
            if let Some(arr) = v.get("pinned").and_then(|x| x.as_array()) {
                let list: Vec<String> = arr
                    .iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect();
                let _ = save_pinned(&list);
            }
        }
        "getWindows" => {
            call_js_json(webview, "suraReceiveWindows", &windows_json());
        }
        "getSystem" => {
            call_js_json(webview, "suraReceiveSystem", &system_info_json());
        }
        "focusWindow" => {
            if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
                focus_window(id as u32);
            }
        }
        "minimizeWindow" => {
            if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
                minimize_window(id as u32);
            }
        }
        "setDesktop" => {
            if let Some(d) = v.get("desktop").and_then(|x| x.as_u64()) {
                set_desktop(d as u32);
            }
        }
        "setVolume" => {
            if let Some(val) = v.get("value").and_then(|x| x.as_i64()) {
                let _ = Command::new("pactl").args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{}%", val)]).spawn();
            }
        }
        "setBrightness" => {
            if let Some(val) = v.get("value").and_then(|x| x.as_i64()) {
                let _ = Command::new("brightnessctl").args(["set", &format!("{}%", val)]).spawn();
            }
        }
        "setNightLight" => {
            if let Some(on) = v.get("value").and_then(|x| x.as_bool()) {
                if on {
                    let _ = Command::new("redshift").args(["-O", "3500"]).spawn();
                } else {
                    let _ = Command::new("redshift").arg("-x").spawn();
                }
            }
        }
        "setWifi" => {
            // best-effort toggle via nmcli not guaranteed; no-op placeholder
        }
        "setBt" => {
            // best-effort; no-op placeholder
        }
        "saveKeybinds" => {
            if let Some(data) = v.get("data").and_then(|x| x.as_str()) {
                let path = dirs_home() + "/.config/sura-orbit/keybinds.json";
                let _ = std::fs::create_dir_all(dirs_home() + "/.config/sura-orbit");
                let _ = std::fs::write(path, data);
            }
        }
        _ => {}
    }
}

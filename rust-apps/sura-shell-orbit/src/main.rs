use gtk::prelude::*;
use gtk::{Window, WindowType, cairo};
use gdk::prelude::*;
use webkit2gtk::{WebView, WebViewExt, UserContentManager, UserContentManagerExt};
use javascriptcore::ValueExt;
use gdk::RGBA;
use serde_json::json;
use std::fs;
use std::process::Command;

mod backend;
use backend::{apps_json, desktop_json, battery_json, resolve_icon, battery_info};

fn main() {
    gtk::init().expect("gtk init");

    let ucm = UserContentManager::new();
    ucm.register_script_message_handler("sura");

    let webview = WebView::with_user_content_manager(&ucm);
    webview.set_background_color(&RGBA::new(0.0, 0.0, 0.0, 0.0));

    let css = include_str!("../assets/style.css");
    let js = include_str!("../assets/app.js");
    let html = include_str!("../assets/index.html");

    let apps = apps_json();
    let desktop = desktop_json();
    let battery = battery_json();

    let full_html = html
        .replace("{{STYLE}}", css)
        .replace("{{SCRIPT}}", js)
        .replace("{{APPS_JSON}}", &apps)
        .replace("{{DESKTOP_JSON}}", &desktop)
        .replace("{{BATTERY_JSON}}", &battery);

    webview.load_html(&full_html, None);

    let window = Window::new(WindowType::Toplevel);
    window.set_title("sura-desktop");
    window.set_decorated(false);
    window.set_app_paintable(true);
    window.set_type_hint(gdk::WindowTypeHint::Desktop);
    window.set_skip_taskbar_hint(true);
    window.set_keep_below(true);

    window.add(&webview);

    let webview_cb = webview.clone();
    ucm.connect_script_message_received(Some("sura"), move |_ucm, js_result| {
        if let Some(val) = js_result.js_value() {
            let msg = val.to_str().to_string();
            handle_message(&webview_cb, &msg);
        }
    });

    window.connect_draw(|_, cr| {
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.0);
        cr.set_operator(cairo::Operator::Source);
        let _ = cr.paint();
        glib::Propagation::Proceed
    });

    window.fullscreen();
    window.show_all();

    gtk::main();
}

fn handle_message(webview: &WebView, msg: &str) {
    let v: serde_json::Value = serde_json::from_str(msg).unwrap_or_default();
    let cmd = v.get("cmd").and_then(|x| x.as_str()).unwrap_or("");
    match cmd {
        "launch" => {
            if let Some(exec) = v.get("exec").and_then(|x| x.as_str()) {
                let _ = Command::new("sh").arg("-c").arg(exec).spawn();
            }
        }
        "getBattery" => {
            let info = battery_info();
            let script = format!("window.suraReceiveBattery({});", info);
            let _ = webview.run_javascript(&script, None::<&webkit2gtk::gio::Cancellable>, |_r| {});
        }
        "resolveIcon" => {
            if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
                let path = resolve_icon(name);
                let script = format!(
                    "window.suraReceiveIcon({:?}, {:?});",
                    name, path
                );
                let _ = webview.run_javascript(&script, None::<&webkit2gtk::gio::Cancellable>, |_r| {});
            }
        }
        _ => {}
    }
}

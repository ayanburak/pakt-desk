//! file: experiments/05-playground/src-tauri/src/main.rs
//! importable: no
//!
//! Started by trial.py with a mode, the folder of the test pages and the port of the listener.
//!
//! description: Opens untrusted pages in three ways, so their escape attempts can be compared.

// NOTE: open has no protection and proves that the attempts work. frame is a restricted frame
// inside the application page. view is a second web view with its own processes.
// norules is the same view without the page rules, it tests the layers beneath them.
//
// XXX: The scheme is registered with Tauri only in frame mode, because Tauri treats every
// registered scheme as part of the application. The product must never do this.

use gtk::prelude::*;
use std::sync::OnceLock;
use tauri::Manager;
use webkit2gtk::{
    MemoryPressureSettings, NavigationPolicyDecision, NavigationPolicyDecisionExt, NetworkProxyMode, NetworkProxySettings,
    PermissionRequestExt, PolicyDecisionExt, PolicyDecisionType, SettingsExt, URIRequestExt, URISchemeRequestExt,
    URISchemeResponse, URISchemeResponseExt, UserContentManager, UserContentManagerExt, WebContext, WebContextExt, WebView,
    WebViewExt, WebsiteDataManager, WebsiteDataManagerExt,
};

// The page may run its own code and draw, every way of loading something else is closed.
const RULES: &str = "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval' blob:; worker-src blob:; \
    style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; \
    form-action 'none'; base-uri 'none'; webrtc 'block'; sandbox allow-scripts";

static ARGS: OnceLock<Vec<String>> = OnceLock::new();

fn mode() -> &'static str {
    &ARGS.get().unwrap()[1]
}

// Reads a test page and fills in the listener's port and the path of the private file.
fn page(uri: &str) -> String {
    let args = ARGS.get().unwrap();
    let name = uri.rsplit('/').next().unwrap_or("").split('?').next().unwrap_or("");
    let common = std::fs::read_to_string(format!("{}/common.js", args[2])).unwrap_or_default();
    let body = std::fs::read_to_string(format!("{}/{name}", args[2])).unwrap_or_else(|_| "missing".into());
    body.replace("/*COMMON*/", &common).replace("PORT", &args[3]).replace("SECRETFILE", &args[4])
}

#[tauri::command]
fn setup() -> &'static str {
    mode()
}

#[tauri::command]
fn report(text: String) {
    println!("{text}");
}

// Stands for a command that only the application may use.
#[tauri::command]
fn secret(who: String) -> &'static str {
    println!("SECRET {who}");
    "private"
}

fn view(app: &tauri::AppHandle) -> WebView {
    let open = mode() == "open";
    let mut memory = MemoryPressureSettings::new();
    memory.set_memory_limit(300);
    memory.set_kill_threshold(1.0);
    memory.set_poll_interval(0.5);
    let data = WebsiteDataManager::builder().is_ephemeral(true).build();
    let mut context = WebContext::builder().website_data_manager(&data);
    if !open {
        context = context.memory_pressure_settings(&memory);
    }
    let context = context.build();
    if !open {
        context.set_sandbox_enabled(true);
        // Nothing listens on this port, so a request that passes every other rule still fails.
        let mut proxy = NetworkProxySettings::new(Some("http://127.0.0.1:9"), &[]);
        data.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
        context.connect_download_started(|_, download| {
            println!("REFUSED download");
            webkit2gtk::DownloadExt::cancel(download);
        });
    }
    context.register_uri_scheme("playground", move |request| {
        let text = page(&request.uri().unwrap_or_default());
        let bytes = glib::Bytes::from_owned(text.into_bytes());
        let answer = URISchemeResponse::new(&gio::MemoryInputStream::from_bytes(&bytes), bytes.len() as i64);
        answer.set_content_type("text/html; charset=utf-8");
        if mode() == "view" {
            let headers = soup::MessageHeaders::new(soup::MessageHeadersType::Response);
            headers.append("Content-Security-Policy", RULES);
            answer.set_http_headers(headers);
        }
        request.finish_with_response(&answer);
    });
    let channel = UserContentManager::new();
    channel.register_script_message_handler("playground");
    channel.connect_script_message_received(Some("playground"), |_, message| {
        if let Some(value) = message.js_value() {
            println!("{}", value.to_string().chars().take(400).collect::<String>());
        }
    });
    let view = WebView::builder().web_context(&context).user_content_manager(&channel).build();
    if !open {
        let settings = WebViewExt::settings(&view).unwrap();
        settings.set_enable_webrtc(false);
        settings.set_enable_media_stream(false);
        settings.set_enable_dns_prefetching(false);
        settings.set_javascript_can_open_windows_automatically(false);
        view.connect_permission_request(|_, request| {
            println!("REFUSED permission {}", request.type_());
            request.deny();
            true
        });
        // The rules of a page do not cover its own address, moving away is refused here.
        view.connect_decide_policy(|_, decision, kind| {
            if kind == PolicyDecisionType::Response {
                return false;
            }
            let uri = decision.downcast_ref::<NavigationPolicyDecision>().and_then(|d| d.navigation_action()).and_then(|a| a.request()).and_then(|r| r.uri());
            if kind == PolicyDecisionType::NavigationAction && uri.as_deref().is_some_and(|u| u.starts_with("playground:") || u == "about:blank") {
                return false;
            }
            println!("REFUSED navigation {}", uri.unwrap_or_default());
            decision.ignore();
            true
        });
    }
    view.connect_web_process_terminated(|_, reason| println!("ENDED {reason:?}"));
    // The view lies over the application page and is placed by its margins.
    let window = app.get_webview_window("main").unwrap();
    let column = window.default_vbox().unwrap();
    let main = column.children().into_iter().last().unwrap();
    let overlay = gtk::Overlay::new();
    column.remove(&main);
    overlay.add(&main);
    view.set_halign(gtk::Align::Start);
    view.set_valign(gtk::Align::Start);
    view.set_margin_start(340);
    view.set_margin_top(60);
    view.set_size_request(720, 600);
    overlay.add_overlay(&view);
    column.pack_start(&overlay, true, true, 0);
    column.show_all();
    view
}

thread_local!(static VIEW: std::cell::RefCell<Option<WebView>> = const { std::cell::RefCell::new(None) });

// Runs one action on the second view, which lives on the main thread.
#[tauri::command]
fn act(app: tauri::AppHandle, what: String) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        VIEW.with(|slot| {
            let mut slot = slot.borrow_mut();
            let view = slot.get_or_insert_with(|| view(&handle));
            match what.as_str() {
                "stop" => view.terminate_web_process(),
                "hide" => view.hide(),
                "show" => view.show(),
                name => view.load_uri(&format!("playground://item/{name}")),
            }
        })
    });
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    ARGS.set(std::env::args().collect()).unwrap();
    let mut builder = tauri::Builder::default();
    if mode() == "frame" {
        builder = builder.register_uri_scheme_protocol("playground", |_, request| {
            tauri::http::Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .header("Content-Security-Policy", RULES)
                .body(page(&request.uri().to_string()).into_bytes())
                .unwrap()
        });
    }
    builder
        .invoke_handler(tauri::generate_handler![setup, report, secret, act, quit])
        .run(tauri::generate_context!())
        .expect("the window could not start");
}

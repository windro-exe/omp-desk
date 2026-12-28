#[cfg(desktop)]
mod agents;
#[cfg(desktop)]
mod host;
#[cfg(desktop)]
mod link;
#[cfg(desktop)]
#[allow(dead_code)] // the Rust app and the server keep a log
mod log;
#[cfg(desktop)]
mod notes;
#[cfg(desktop)]
mod open;
#[cfg(desktop)]
mod plugins;
#[cfg(desktop)]
mod services;
#[cfg(desktop)]
mod sessions;
#[cfg(desktop)]
mod shell;
#[cfg(desktop)]
mod shop;

use tauri::{WebviewUrl, WebviewWindowBuilder};

#[cfg(mobile)]
#[tauri::mobile_entry_point]
fn mobile() {
    tauri::Builder::default()
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default()).build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start");
}

#[cfg(desktop)]
pub fn run() {
    use tauri::{Manager, WindowEvent, menu::MenuBuilder, tray::TrayIconBuilder};

    fn show(app: &tauri::AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let shell = shell::App(app.handle().clone());
            let (host, boot) = tauri::async_runtime::block_on(async { let h = host::Host::start(shell).await; let door = h.door().await; door.map(|d| (h, d)) })?;
            app.manage(host);
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("omp")
                .inner_size(1320.0, 860.0)
                .min_inner_size(380.0, 480.0)
                .decorations(false)
                .background_color(tauri::window::Color(23, 23, 23, 255))
                .initialization_script(format!("window.__OMP__={boot}"))
                .build()?;
            let menu = MenuBuilder::new(app).text("show", "Open omp").separator().text("quit", "Quit").build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().expect("bundled icon").clone())
                .tooltip("omp")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| if e.id() == "quit" { app.exit(0) } else { show(app) })
                .on_tray_icon_event(|tray, e| {
                    if let tauri::tray::TrayIconEvent::DoubleClick { .. } = e {
                        show(tray.app_handle())
                    }
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<std::sync::Arc<host::Host>>().should_stay()
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to start");
}

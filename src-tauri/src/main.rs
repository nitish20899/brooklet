// The desktop app: one window around the same local server that the `brooklet` program runs. The server
// listens on this computer only and keeps your data in the app's own folder. The window shows the app's
// pages and nothing else: a link to the web opens in your own browser.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// The same port every time, so the page's own preferences (theme, columns) are kept between runs.
/// If something else has it, the server picks a free one.
const PORT: u16 = 47610;

/// For checking a build without touching anyone's data: a folder to use instead of the app's own. The
/// app then starts with its window hidden, gives its first page a moment to run, says so, and quits.
const SMOKE_DIR: &str = "BROOKLET_SMOKE_DIR";
const SMOKE_WAIT: Duration = Duration::from_millis(1200);

/// What the server may ask of the desktop: open a web page in the browser, save a file where the person
/// chooses, and come back to the front when they are done in the browser.
struct Shell(AppHandle);

fn bring_to_front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

impl brooklet::Desktop for Shell {
    fn open_url(&self, url: &str) -> Result<(), String> {
        let url = web_address(url).ok_or("Only web addresses can be opened.")?;
        self.0
            .opener()
            .open_url(url.as_str(), None::<&str>)
            .map_err(|e| e.to_string())
    }

    fn save_file(&self, suggested_name: &str, contents: &[u8]) -> Result<Option<PathBuf>, String> {
        let Some(picked) = self
            .0
            .dialog()
            .file()
            .set_file_name(suggested_name)
            .blocking_save_file()
        else {
            return Ok(None); // closed without choosing
        };
        let path = picked.into_path().map_err(|e| e.to_string())?;
        std::fs::write(&path, contents).map_err(|e| format!("The file could not be saved: {e}"))?;
        Ok(Some(path))
    }

    fn come_forward(&self) {
        bring_to_front(&self.0);
    }
}

/// An http or https address, or nothing.
fn web_address(text: &str) -> Option<url::Url> {
    let url = url::Url::parse(text).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

fn main() {
    let smoke = std::env::var_os(SMOKE_DIR).map(PathBuf::from);

    tauri::Builder::default()
        // Opening the app a second time brings the window that is already open to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            bring_to_front(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let data_dir = match smoke.as_ref() {
                Some(dir) => dir.join("data"),
                // The folder the app has always kept its data in, so a new version finds it where it was:
                // ~/Library/Application Support/Brooklet/data on a Mac, %APPDATA%\Brooklet\data on Windows.
                None => app.path().config_dir()?.join(brooklet::NAME).join("data"),
            };
            let running = tauri::async_runtime::block_on(brooklet::start(brooklet::Options {
                port: PORT,
                or_any_port: true,
                data_dir,
                desktop: Some(Arc::new(Shell(handle.clone()))),
            }))
            .map_err(|e| format!("Brooklet could not start its local server: {e}"))?;

            let home = url::Url::parse(&running.url)?;
            let origin = home.origin();
            let opener = handle.clone();
            let checking = smoke.is_some();
            let reported = AtomicBool::new(false);

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(home.clone()))
                .title(brooklet::NAME)
                .inner_size(1360.0, 900.0)
                .min_inner_size(760.0, 560.0)
                .visible(!checking)
                // The app's own pages stay in the window; anything else goes to the browser.
                .on_navigation(move |url| {
                    if url.origin() == origin {
                        return true;
                    }
                    if url.scheme() == "https" {
                        let _ = opener.opener().open_url(url.as_str(), None::<&str>);
                    }
                    false
                })
                .on_page_load(move |window, payload| {
                    if checking
                        && payload.event() == PageLoadEvent::Finished
                        && !reported.swap(true, Ordering::SeqCst)
                    {
                        let (app, url) = (window.app_handle().clone(), payload.url().to_string());
                        std::thread::spawn(move || {
                            std::thread::sleep(SMOKE_WAIT);
                            println!("SMOKE OK: {} {} | {url}", brooklet::NAME, brooklet::VERSION);
                            app.exit(0);
                        });
                    }
                })
                .build()?;

            println!(
                "{} is running at {} (data in {})",
                brooklet::NAME,
                running.url,
                running.data_dir.display()
            );
            app.manage(running);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Brooklet could not start");
}

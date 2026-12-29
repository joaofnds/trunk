use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Runtime};

use super::instance::{DISCARD_AT_EXIT, effective_uid, hear};
use super::native::{MouseStep, Turn};
use super::page::{PAGE_DEADLINE, Page, evaluate, loaded_webview};
use super::{Result, native};
use crate::drive_socket;
use crate::idle::Idle;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
enum Request {
    Ping,
    Eval {
        js: String,
    },
    Snapshot {
        path: PathBuf,
    },
    Capture {
        path: PathBuf,
    },
    Alert,
    Press {
        button: String,
    },
    MenuBar {
        path: Vec<String>,
    },
    Mouse {
        steps: Vec<MouseStep>,
    },
    Wheel(Turn),
    Key {
        combo: String,
    },
    InsertText {
        text: String,
    },
    Clipboard,
    SetClipboard {
        text: String,
    },
    Resize {
        width: f64,
        height: f64,
    },
    Active {
        active: bool,
    },
    Drawing,
    HearsUserPointer,
    Feature {
        name: String,
    },
    Quit {
        #[serde(default)]
        discard: bool,
    },
}

pub(super) fn serve<R: Runtime>(
    app: AppHandle<R>,
    dir: &Path,
    page: Arc<Page>,
    idle: Arc<Mutex<Idle>>,
) -> Result<()> {
    let listener = drive_socket::bind(dir)?;
    drive_socket::announce_listening(dir)?;

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if peer_uid(&stream) != Some(effective_uid()) {
                continue;
            }

            hear(&idle);
            let app = app.clone();
            let page = Arc::clone(&page);
            let idle = Arc::clone(&idle);
            std::thread::spawn(move || {
                answer(&app, &page, stream);
                hear(&idle);
            });
        }
    });

    Ok(())
}

fn answer<R: Runtime>(app: &AppHandle<R>, page: &Page, mut stream: UnixStream) {
    // A peer that never finishes its line would otherwise hold this thread forever.
    if stream.set_read_timeout(Some(PAGE_DEADLINE)).is_err() {
        return;
    }

    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return;
    }

    let request = serde_json::from_str::<Request>(&line);
    let quit = match &request {
        Ok(Request::Quit { discard }) => Some(*discard),
        _ => None,
    };
    let reply = match request {
        Ok(request) => handle(app, page, request),
        Err(error) => Err(format!("unreadable request: {error}").into()),
    };
    let body = match reply {
        Ok(value) => json!({ "ok": true, "value": value }),
        Err(error) => json!({ "ok": false, "error": error.to_string() }),
    };

    let _ = writeln!(stream, "{body}");
    drop(stream);
    if let Some(discard) = quit {
        DISCARD_AT_EXIT.store(discard, Ordering::Relaxed);
        app.exit(0);
    }
}

fn handle<R: Runtime>(app: &AppHandle<R>, page: &Page, request: Request) -> Result<Value> {
    match request {
        Request::Ping | Request::Quit { .. } => Ok(Value::Null),
        Request::Eval { js } => evaluate(app, page, &js),
        Request::Snapshot { path } => native::snapshot(loaded_webview(page)?, &path),
        Request::Capture { path } => native::capture(loaded_webview(page)?, &path),
        Request::Alert => native::alert(),
        Request::Press { button } => native::press(button),
        Request::MenuBar { path } => native::choose_menu_bar(path),
        Request::Mouse { steps } => native::mouse(loaded_webview(page)?, steps),
        Request::Wheel(turn) => {
            let webview = loaded_webview(page)?;
            page.hearing("wheel", || native::turn_wheel(webview, turn))
        }
        Request::Key { combo } => {
            let webview = loaded_webview(page)?;
            page.hearing("keyup", || native::press_key(webview, &combo))
        }
        Request::InsertText { text } => {
            let webview = loaded_webview(page)?;
            page.hearing("input", || native::insert_text(webview, text))
        }
        Request::Clipboard => {
            // The page answers only once it has done the copy the last key asked for,
            // which comes after the keyup that ends the key's own request.
            evaluate(app, page, "null")?;
            native::clipboard()
        }
        Request::SetClipboard { text } => native::set_clipboard(text),
        Request::Resize { width, height } => native::resize(loaded_webview(page)?, width, height),
        Request::Active { active } if active == native::is_active() => Ok(Value::Null),
        Request::Active { active } => {
            let webview = loaded_webview(page)?;
            let event = if active { "focus" } else { "blur" };
            page.hearing(event, || native::set_active(webview, active))
        }
        Request::Drawing => native::drawing(loaded_webview(page)?),
        Request::HearsUserPointer => native::hears_user_pointer(loaded_webview(page)?),
        Request::Feature { name } => native::feature(loaded_webview(page)?, name),
    }
}

fn peer_uid(stream: &UnixStream) -> Option<u32> {
    let mut uid = 0;
    let mut gid = 0;
    // SAFETY: the descriptor is the live socket `stream` owns, and both out
    // pointers are valid for the call.
    let status = unsafe { libc::getpeereid(stream.as_raw_fd(), &raw mut uid, &raw mut gid) };

    (status == 0).then_some(uid)
}

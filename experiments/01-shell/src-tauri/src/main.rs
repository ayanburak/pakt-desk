//! file: experiments/01-shell/src-tauri/src/main.rs
//! importable: no
//!
//! Start it with the path of a Markdown file. TRIAL_AUTO makes the page run its measurements,
//! print them and close.
//!
//! description: Smallest Tauri window that holds a document, a conversation and a real terminal.

// NOTE: The terminal lives in the window process here. In the product it belongs to the core,
// which trial 04 covers.

use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::sync::{Arc, Condvar, Mutex};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::State;

// The page confirms what it has drawn. Reading stops above this limit, so a fast command
// waits for the screen and memory stays flat.
const LIMIT: usize = 1 << 20;

#[derive(Default)]
struct Term {
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    pending: Arc<(Mutex<usize>, Condvar)>,
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }
}

#[tauri::command]
fn term_open(cols: u16, rows: u16, out: Channel<InvokeResponseBody>, term: State<Term>) -> Result<(), String> {
    let pair = native_pty_system().openpty(size(cols, rows)).map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new("bash");
    cmd.args(["--norc", "--noprofile"]);
    cmd.env("TERM", "xterm-256color");
    cmd.env("PS1", "$ ");
    cmd.env("HISTFILE", "/dev/null");
    pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    *term.writer.lock().unwrap() = Some(pair.master.take_writer().map_err(|e| e.to_string())?);
    *term.master.lock().unwrap() = Some(pair.master);
    // The kernel hands over at most 4 KB at a time. One thread collects, the other sends all of
    // it together, so the page receives a few large pieces instead of many small ones.
    let shared = Arc::new((Mutex::new((Vec::<u8>::new(), false)), Condvar::new()));
    let filling = shared.clone();
    std::thread::spawn(move || {
        let mut buf = [0; 1 << 16];
        let (data, wake) = &*filling;
        loop {
            let n = reader.read(&mut buf).unwrap_or(0);
            let mut data = wake.wait_while(data.lock().unwrap(), |d| d.0.len() > LIMIT).unwrap();
            data.0.extend_from_slice(&buf[..n]);
            data.1 = n == 0;
            wake.notify_all();
            if n == 0 {
                break;
            }
        }
    });
    let pending = term.pending.clone();
    std::thread::spawn(move || loop {
        let (count, drawn) = &*pending;
        drop(drawn.wait_while(count.lock().unwrap(), |c| *c > LIMIT).unwrap());
        let (data, wake) = &*shared;
        let mut data = wake.wait_while(data.lock().unwrap(), |d| d.0.is_empty() && !d.1).unwrap();
        let piece = std::mem::take(&mut data.0);
        wake.notify_all();
        drop(data);
        if piece.is_empty() {
            break;
        }
        *count.lock().unwrap() += piece.len();
        if out.send(InvokeResponseBody::Raw(piece)).is_err() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(4));
    });
    Ok(())
}

#[tauri::command]
fn term_drawn(bytes: usize, term: State<Term>) {
    let (count, wake) = &*term.pending;
    let mut count = count.lock().unwrap();
    *count = count.saturating_sub(bytes);
    wake.notify_one();
}

#[tauri::command]
fn term_write(text: String, term: State<Term>) -> Result<(), String> {
    let mut writer = term.writer.lock().unwrap();
    writer.as_mut().ok_or("terminal is closed")?.write_all(text.as_bytes()).map_err(|e| e.to_string())
}

#[tauri::command]
fn term_resize(cols: u16, rows: u16, term: State<Term>) -> Result<(), String> {
    match term.master.lock().unwrap().as_ref() {
        Some(master) => master.resize(size(cols, rows)).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[tauri::command]
fn doc_read() -> Result<String, String> {
    let path = std::env::args().nth(1).ok_or("no document was given")?;
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

// The new text lands next to the file first, an interrupted save leaves the old one intact.
#[tauri::command]
fn doc_save(text: String) -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("no document was given")?;
    let temp = format!("{path}.new");
    std::fs::write(&temp, text).and_then(|_| std::fs::rename(&temp, &path)).map_err(|e| e.to_string())
}

#[tauri::command]
fn auto() -> bool {
    std::env::var_os("TRIAL_AUTO").is_some()
}

#[tauri::command]
fn report(text: String) {
    println!("{text}");
    let _ = std::io::stdout().flush();
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .manage(Term::default())
        .invoke_handler(tauri::generate_handler![term_open, term_drawn, term_write, term_resize, doc_read, doc_save, auto, report, quit])
        .run(tauri::generate_context!())
        .expect("the window could not start");
}

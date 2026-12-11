//! Testserver for nettlesertestene: serverer den bygde frontenden og kommandoene over HTTP, mot
//! den ekte [`skolecas_api::Session`]. Brukes bare av `ui/e2e/`; den er ikke en del av appen.
//!
//! ```text
//! cargo run -p skolecas-api --example e2e_server -- --dist ui/dist --work /tmp/arbeidsmappe
//! ```
//!
//! Serveren lytter bare på `127.0.0.1`, skriver bare i arbeidsmappen og avslutter når
//! standard inn lukkes. Filvelgeren er byttet ut med testkommandoen `test_set_dialog_path`, som
//! tar et filnavn i arbeidsmappen.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};
use skolecas_api::rpc::{self, FileChooser, lock};
use skolecas_api::{ErrorDto, Host, msg};

// Eksporterte bilder sendes som base64.
const MAX_BODY: usize = 1 << 25;
/// Samme cross-origin-isolering som appen (`tauri.conf.json`): Python-delappen trenger delt minne.
const ISOLATION: &str =
    "Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n";

/// Samme CSP som appen (`app.security.csp` i `tauri.conf.json`), på alle svar. I appen legges den
/// også på Python-workeren (`create_main_window` i src-tauri), så Pyodide testes under den.
fn csp_header() -> &'static str {
    static HEADER: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HEADER.get_or_init(|| {
        let config: Value =
            serde_json::from_str(include_str!("../../../src-tauri/tauri.conf.json"))
                .expect("tauri.conf.json er ikke JSON");
        let csp = config["app"]["security"]["csp"].as_str().expect("tauri.conf.json mangler CSP");
        format!("Content-Security-Policy: {csp}\r\n")
    })
}

/// En feil i selve testserveren.
fn raw(e: impl std::fmt::Display) -> ErrorDto {
    msg!("raw", text = e.to_string()).into()
}

struct Server {
    host: Mutex<Host>,
    dist: PathBuf,
    work: PathBuf,
    /// Det «brukeren velger» neste gang en filvelger vises; `None` er avbryt.
    chosen: Mutex<Option<PathBuf>>,
    /// Har grensesnittet bedt om å bli sjekket før lukking (`check_before_closing`)? Lest av
    /// testene med `test_close_check`.
    close_check: std::sync::atomic::AtomicBool,
}

impl FileChooser for Server {
    fn open_path(&self) -> Option<PathBuf> {
        self.chosen.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn save_path(&self, _suggested: &str) -> Option<PathBuf> {
        self.open_path()
    }
}

impl Server {
    fn new_host(&self) -> Host {
        Host::new(Some(self.work.join("data")))
    }

    fn command(&self, command: &str, args: Value) -> Result<Value, ErrorDto> {
        match command {
            "test_set_dialog_path" => {
                let name = match &args["name"] {
                    Value::Null => None,
                    Value::String(n) if Path::new(n).file_name() == Some(n.as_ref()) => {
                        Some(self.work.join(n))
                    }
                    other => return Err(raw(format!("ugyldig filnavn: {other}"))),
                };
                *self.chosen.lock().unwrap_or_else(PoisonError::into_inner) = name;
                Ok(Value::Null)
            }
            // Som å starte appen på nytt: bare det som ligger på disk overlever.
            "test_restart" => {
                let mut host = lock(&self.host);
                *host = self.new_host();
                Ok(Value::Null)
            }
            // Tøm alt, inkludert datamappen.
            "test_reset" => {
                let mut host = lock(&self.host);
                let data = self.work.join("data");
                if data.exists() {
                    std::fs::remove_dir_all(&data).map_err(raw)?;
                }
                *host = self.new_host();
                // Som en ny app: grensesnittet har ikke meldt noe ennå.
                self.close_check.store(false, std::sync::atomic::Ordering::SeqCst);
                Ok(Value::Null)
            }
            "test_title" => Ok(json!(lock(&self.host).title())),
            "test_close_check" => {
                Ok(json!(self.close_check.load(std::sync::atomic::Ordering::SeqCst)))
            }
            // Skallet husker det for å avgjøre lukking; testsiden har ikke noe vindu.
            "check_before_closing" => {
                self.close_check.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(Value::Null)
            }
            // Testsiden har ikke noe vindu å lukke; resten er det samme som i appen.
            "close_window" => {
                rpc::prepare_close(&self.host, args["save"] == true, self).map(|ready| json!(ready))
            }
            c if rpc::FILE_COMMANDS.contains(&c) => rpc::call_file(&self.host, c, args, self),
            // Samme vern mot panic som motortråden i appen.
            c => rpc::call_guarded(&self.host, c, args),
        }
    }

    fn file(&self, path: &str) -> Option<(&'static str, Vec<u8>)> {
        let relative = Path::new(path.trim_start_matches('/'));
        if !relative.components().all(|c| matches!(c, Component::Normal(_))) {
            return None;
        }
        let mut full = self.dist.join(relative);
        if full.is_dir() {
            full = full.join("index.html");
        }
        let kind = match full.extension()?.to_str()? {
            "html" => "text/html; charset=utf-8",
            "js" => "text/javascript",
            "css" => "text/css",
            "json" => "application/json",
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "woff2" => "font/woff2",
            "woff" => "font/woff",
            "ttf" => "font/ttf",
            "wasm" => "application/wasm",
            "mjs" => "text/javascript",
            "zip" => "application/zip",
            "whl" => "application/zip",
            _ => "application/octet-stream",
        };
        Some((kind, std::fs::read(full).ok()?))
    }

    fn serve(&self, stream: TcpStream, authority: &str) -> std::io::Result<()> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut parts = line.split_whitespace();
        let (Some(method), Some(target)) = (parts.next(), parts.next()) else { return Ok(()) };
        let (method, target) = (method.to_owned(), target.to_owned());
        let mut headers = HashMap::new();
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        let mut respond = |status: &str, kind: &str, body: &[u8]| {
            let stream = reader.get_mut();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
                 Cache-Control: no-store\r\n{ISOLATION}{}Connection: close\r\n\r\n",
                body.len(),
                csp_header()
            )?;
            stream.write_all(body)
        };
        // Andre nettsider skal ikke kunne snakke med serveren gjennom et lånt vertsnavn.
        if headers.get("host").map(String::as_str) != Some(authority) {
            return respond("403 Forbidden", "text/plain", b"feil vert");
        }
        match method.as_str() {
            "GET" => {
                let path = target.split('?').next().unwrap_or("/");
                match self.file(path) {
                    Some((kind, body)) => respond("200 OK", kind, &body),
                    None => respond("404 Not Found", "text/plain", b"finnes ikke"),
                }
            }
            "POST" if target == "/rpc" => {
                if headers.get("content-type").map(String::as_str) != Some("application/json") {
                    return respond("415 Unsupported Media Type", "text/plain", b"bare JSON");
                }
                let length: usize =
                    headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                if length > MAX_BODY {
                    return respond("413 Payload Too Large", "text/plain", b"for stor");
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body)?;
                // Motortiden (kommandoen og svaret som tekst) går med i `Server-Timing`, så
                // ytelsesmålingen i e2e/ytelse-ui.mjs kan skille den fra transporten.
                let started = std::time::Instant::now();
                let result =
                    serde_json::from_slice::<Value>(&body).map_err(raw).and_then(|request| {
                        let command =
                            request["command"].as_str().ok_or_else(|| raw("mangler kommando"))?;
                        self.command(command, request["args"].clone())
                    });
                let reply = match result {
                    Ok(value) => json!({ "ok": value }),
                    Err(error) => json!({ "error": error }),
                };
                let stream = reader.get_mut();
                let body = reply.to_string();
                let engine = started.elapsed().as_secs_f64() * 1e3;
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
                     Server-Timing: motor;dur={engine:.3}\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
            }
            _ => respond("405 Method Not Allowed", "text/plain", b"ikke tillatt"),
        }
    }
}

fn option(args: &[String], name: &str) -> Result<PathBuf, String> {
    let at = args.iter().position(|a| a == name).ok_or(format!("mangler {name} <mappe>"))?;
    args.get(at + 1).map(PathBuf::from).ok_or(format!("mangler verdi for {name}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let dist = option(&args, "--dist")?;
    let work = option(&args, "--work")?;
    std::fs::create_dir_all(&work)?;
    let host = Mutex::new(Host::new(Some(work.join("data"))));
    let server = Arc::new(Server {
        host,
        dist,
        work,
        chosen: Mutex::new(None),
        close_check: Default::default(),
    });

    let listener = TcpListener::bind("127.0.0.1:0")?;
    let authority = listener.local_addr()?.to_string();
    println!("listening http://{authority}");
    std::io::stdout().flush()?;
    // Testkjøreren holder standard inn åpen; når den lukkes, er testene ferdige.
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        std::process::exit(0);
    });
    for stream in listener.incoming() {
        let (server, authority) = (Arc::clone(&server), authority.clone());
        let stream = stream?;
        std::thread::spawn(move || {
            if let Err(e) = server.serve(stream, &authority) {
                eprintln!("forbindelsen feilet: {e}");
            }
        });
    }
    Ok(())
}

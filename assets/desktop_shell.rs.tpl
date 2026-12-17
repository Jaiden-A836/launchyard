//! Local desktop shell for @@title@@.
//!
//! Serves a small page on 127.0.0.1 that runs the `@@bin@@` command line program
//! with the arguments you type and shows its output. It only listens on the
//! loopback interface, checks the `Host` header and requires a random token, so
//! other pages in your browser cannot drive it.
//!
//! Run it with `cargo run --example desktop_shell`.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const BIN: &str = "@@bin@@";
const TITLE: &str = "@@title@@";
const MAX_REQUEST: usize = 64 * 1024;
const RUN_TIMEOUT: Duration = Duration::from_secs(30);

fn main() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let token = new_token();
    let url = format!("http://127.0.0.1:{port}/?t={token}");
    println!("{TITLE} desktop shell: {url}");
    open_browser(&url);
    for stream in listener.incoming().flatten() {
        if let Err(err) = handle(stream, port, &token) {
            eprintln!("request failed: {err}");
        }
    }
    Ok(())
}

fn new_token() -> String {
    let mut token = String::new();
    for _ in 0..2 {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u32(std::process::id());
        token.push_str(&format!("{:016x}", hasher.finish()));
    }
    token
}

fn open_browser(url: &str) {
    let launched = if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", "start", "", url]).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    if launched.is_err() {
        println!("Open the address above in your browser.");
    }
}

struct Request {
    method: String,
    path: String,
    host: String,
    body: String,
}

fn read_request(stream: &mut TcpStream) -> io::Result<Request> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find(&data, b"\r\n\r\n") {
            break pos;
        }
        let read = stream.read(&mut chunk)?;
        if read == 0 || data.len() > MAX_REQUEST {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad request"));
        }
        data.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&data[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let path = first.next().unwrap_or_default().to_owned();
    let mut host = String::new();
    let mut length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            match name.trim().to_ascii_lowercase().as_str() {
                "host" => host = value.trim().to_owned(),
                "content-length" => length = value.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    if length > MAX_REQUEST {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "body too large"));
    }
    let mut body = data[header_end + 4..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(length);
    Ok(Request {
        method,
        path,
        host,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn handle(mut stream: TcpStream, port: u16, token: &str) -> io::Result<()> {
    let request = read_request(&mut stream)?;
    let allowed = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !allowed.contains(&request.host) {
        return respond(&mut stream, 403, "forbidden");
    }
    let query = request.path.split_once('?').map_or("", |parts| parts.1);
    match request.method.as_str() {
        "GET" if form_value(query, "t") == token => respond(&mut stream, 200, &page(token, "", "")),
        "POST" if request.path == "/run" && form_value(&request.body, "t") == token => {
            let args = form_value(&request.body, "args");
            let output = run_program(&split_args(&args));
            respond(&mut stream, 200, &page(token, &args, &output))
        }
        _ => respond(&mut stream, 404, "not found"),
    }
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        403 => "Forbidden",
        _ => "Not Found",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; form-action 'self'\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

fn page(token: &str, args: &str, output: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title>\
<style>body{{font:15px system-ui,sans-serif;max-width:46rem;margin:2rem auto;padding:0 1rem}}\
input[type=text]{{width:70%;padding:.4rem}}pre{{background:#111;color:#ddd;padding:1rem;overflow:auto;white-space:pre-wrap}}</style>\
</head><body><h1>{title}</h1>\
<form method=\"post\" action=\"/run\"><input type=\"hidden\" name=\"t\" value=\"{token}\">\
<label>Arguments <input type=\"text\" name=\"args\" value=\"{args}\" autofocus></label> \
<button type=\"submit\">Run</button></form><pre>{output}</pre></body></html>",
        title = escape(TITLE),
        token = escape(token),
        args = escape(args),
        output = escape(output),
    )
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn form_value(form: &str, key: &str) -> String {
    form.split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(name, _)| *name == key)
        .map(|(_, value)| url_decode(value))
        .unwrap_or_default()
}

fn url_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            other => out.push(other),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Split on whitespace; double quotes group words that contain spaces.
fn split_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for ch in text.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    args
}

fn sibling_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let profile_dir = exe.parent()?.parent()?;
    let name = format!("{BIN}{}", std::env::consts::EXE_SUFFIX);
    let candidate = profile_dir.join(name);
    candidate.is_file().then_some(candidate)
}

fn run_program(args: &[String]) -> String {
    let mut command = match sibling_binary() {
        Some(path) => Command::new(path),
        None => {
            let mut cargo = Command::new("cargo");
            cargo.args(["run", "--quiet", "--"]);
            cargo.current_dir(env!("CARGO_MANIFEST_DIR"));
            cargo
        }
    };
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => return format!("could not start {BIN}: {err}"),
    };
    let readers: Vec<_> = [
        child.stdout.take().map(spawn_reader),
        child.stderr.take().map(spawn_reader),
    ]
    .into_iter()
    .flatten()
    .collect();
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if started.elapsed() > RUN_TIMEOUT => {
                child.kill().ok();
                child.wait().ok();
                break None;
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => break None,
        }
    };
    let mut text = String::new();
    for reader in readers {
        text.push_str(&reader.join().unwrap_or_default());
    }
    match status {
        Some(status) if !status.success() => text.push_str(&format!("\n[exit status: {status}]")),
        None => text.push_str("\n[stopped: did not finish in time]"),
        Some(_) => {}
    }
    text
}

fn spawn_reader<R: Read + Send + 'static>(mut source: R) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        source.read_to_end(&mut buffer).ok();
        String::from_utf8_lossy(&buffer).into_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_arguments() {
        assert_eq!(split_args("add \"buy milk\" --tag home"), vec!["add", "buy milk", "--tag", "home"]);
        assert_eq!(split_args("  "), Vec::<String>::new());
        assert_eq!(split_args("\"\""), vec![String::new()]);
    }

    #[test]
    fn decodes_form_values() {
        assert_eq!(form_value("t=abc&args=add+%22x%22", "args"), "add \"x\"");
        assert_eq!(form_value("t=abc", "args"), "");
        assert_eq!(url_decode("100%"), "100%");
    }

    #[test]
    fn escapes_html() {
        assert_eq!(escape("<a href=\"x\">&'"), "&lt;a href=&quot;x&quot;&gt;&amp;&#39;");
    }
}

mod books;
mod imdb;
#[cfg(all(target_os = "macos", feature = "mac-app"))]
mod mac;
mod saved;
use media_finder::Library;
use std::io::Read;
use tiny_http::{Header, Method, Request, Response, Server};

#[cfg(any(test, all(target_os = "macos", feature = "mac-app")))]
fn external_link(body: &str) -> Option<String> {
    let data: serde_json::Value = serde_json::from_str(body).ok()?;
    let fields = data.as_object()?;
    if fields.len() != 1 {
        return None;
    }
    let (key, v) = fields.iter().next()?;
    let v = v.as_str()?;
    if v.trim().is_empty() || v.len() > 800 || v.chars().any(char::is_control) {
        return None;
    }
    let numeric = |s: &str| !s.is_empty() && s.len() <= 12 && s.bytes().all(|c| c.is_ascii_digit());
    let enc = || v.bytes().map(|b| format!("%{b:02X}")).collect::<String>();
    Some(match key.as_str() {
        "imdb" if imdb::valid_id(v) => format!("https://www.imdb.com/title/{v}/"),
        "watch" => format!("https://www.justwatch.com/us/search?q={}", enc()),
        "books" => format!("https://openlibrary.org/search?q={}", enc()),
        "book" if numeric(v.strip_prefix("OL")?.strip_suffix("W")?) => {
            format!("https://openlibrary.org/works/{v}")
        }
        "read" if numeric(v) => format!("https://www.gutenberg.org/ebooks/{v}.html.images"),
        "movie" if numeric(v) => format!("https://en.wikipedia.org/?curid={v}"),
        "series" if numeric(v) => format!("https://www.tvmaze.com/shows/{v}"),
        _ => return None,
    })
}
#[test]
fn restrict_external_destinations() {
    for key in ["movie", "series", "read"] {
        assert!(external_link(&serde_json::json!({key:"123"}).to_string()).is_some());
        assert!(external_link(&serde_json::json!({key:"../123"}).to_string()).is_none());
    }
    assert!(external_link(r#"{"book":"OL123W"}"#).is_some());
    assert!(external_link(r#"{"book":"OL12/3W"}"#).is_none());
    assert!(external_link(r#"{"video":"abc123xyz_-"}"#).is_none());
    assert!(external_link(r#"{"video":"https://evil.example/"}"#).is_none());
    assert!(external_link(r#"{"url":"file:///tmp"}"#).is_none());
    assert_eq!(
        external_link(r#"{"books":"a&b"}"#).unwrap(),
        "https://openlibrary.org/search?q=%61%26%62"
    );
}
fn handle(
    req: &mut Request,
    host: &str,
    token: &str,
    library: &std::sync::Mutex<Library>,
) -> Option<(&'static str, Vec<u8>)> {
    let header = |key: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(key))
            .map(|h| h.value.as_str())
    };
    if header("Host") != Some(host) {
        return None;
    }
    match (req.method(), req.url()) {
        (&Method::Get, "/") => Some((
            "text/html; charset=utf-8",
            include_bytes!("../dist/index.html").to_vec(),
        )),
        (&Method::Get, "/app.js") => {
            Some(("text/javascript", include_bytes!("../dist/app.js").to_vec()))
        }
        (&Method::Get, "/app.css") => {
            Some(("text/css", include_bytes!("../dist/app.css").to_vec()))
        }
        (
            &Method::Post,
            path @ ("/search" | "/status" | "/external" | "/reply" | "/imdb" | "/choose" | "/save"
            | "/books" | "/download" | "/epub" | "/position" | "/import" | "/saved"
            | "/copy"),
        ) => {
            // Browsers cannot issue this custom header cross-origin without a successful preflight.
            if header("Origin") != Some(format!("http://{host}").as_str())
                || header("X-Media-Finder") != Some(token)
                || req.body_length()? as u64
                    > match path {
                        "/import" => saved::LIMIT,
                        "/reply" => 4096,
                        _ => 1024,
                    }
            {
                return None;
            }
            let v = if path == "/import" {
                let kind = header("X-Media-Kind")?.to_owned();
                let hex = header("X-Media-Name")?;
                if hex.len() > 510 || hex.len() % 2 != 0 || !hex.is_ascii() {
                    return None;
                }
                let name = String::from_utf8(
                    (0..hex.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                        .collect::<Result<Vec<_>, _>>()
                        .ok()?,
                )
                .ok()?;
                saved::save(
                    library,
                    &kind,
                    &name,
                    req.body_length()? as u64,
                    req.as_reader(),
                )?
            } else if path == "/saved" {
                saved::list(library)
            } else if path == "/status" {
                library.lock().ok()?.status()
            } else {
                let route = path.to_owned();
                let mut body = String::new();
                req.as_reader().take(4097).read_to_string(&mut body).ok()?;

                if route == "/copy" {
                    saved::copy(library, serde_json::from_str::<&str>(&body).ok()?)?
                } else if route == "/reply" {
                    #[derive(serde::Deserialize)]
                    #[serde(deny_unknown_fields)]
                    struct Message {
                        q: String,
                        context: String,
                    }
                    let input: Message = serde_json::from_str(&body).ok()?;
                    serde_json::json!({"answer":library.lock().ok()?.answer(&input.q,&input.context)})
                } else if route == "/imdb" {
                    imdb::search(&serde_json::from_str::<String>(&body).ok()?)?
                } else if route == "/epub" {
                    return Some(("application/epub+zip", books::read(&body)?));
                } else if route == "/position" {
                    books::position(&body)?
                } else if matches!(route.as_str(), "/books" | "/download") {
                    books::handle(&route, &body)?
                } else if route == "/choose" || route == "/save" {
                    #[cfg(all(target_os = "macos", feature = "mac-app"))]
                    {
                        mac::media_action(
                            if route == "/choose" {
                                None
                            } else {
                                Some(serde_json::from_str::<&str>(&body).ok()?)
                            },
                            if route == "/choose" {
                                serde_json::from_str::<&str>(&body).ok()?
                            } else {
                                "music"
                            },
                        )?
                    }
                    #[cfg(not(all(target_os = "macos", feature = "mac-app")))]
                    return None;
                } else if route == "/external" {
                    #[cfg(all(target_os = "macos", feature = "mac-app"))]
                    {
                        let status = std::process::Command::new("/usr/bin/open")
                            .arg(external_link(&body)?)
                            .status()
                            .ok()?;
                        if !status.success() {
                            return None;
                        }
                        serde_json::json!({"opened":true})
                    }
                    #[cfg(not(all(target_os = "macos", feature = "mac-app")))]
                    return None;
                } else {
                    library.lock().ok()?.query(&body)?
                }
            };
            Some(("application/json", serde_json::to_vec(&v).ok()?))
        }
        _ => None,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    #[cfg(not(all(target_os = "macos", feature = "mac-app")))]
    let library = Library::load(std::env::args().skip(1).collect())?;
    #[cfg(all(target_os = "macos", feature = "mac-app"))]
    let library = Library::load(Vec::new())?;
    let library = std::sync::Arc::new(std::sync::Mutex::new(library));
    let server = Server::http("127.0.0.1:0")?;
    let host = server.server_addr().to_string();
    let mut random = [0u8; 32];
    getrandom::getrandom(&mut random)?;
    let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
    #[cfg(not(all(target_os = "macos", feature = "mac-app")))]
    {
        println!("aLLMedia  http://{host}/#{token}");
        serve(server, host, token, library);
    }
    #[cfg(all(target_os = "macos", feature = "mac-app"))]
    {
        let url = format!("http://{host}/#{token}");
        let session = library.clone();
        std::thread::spawn(move || serve(server, host, token, session));
        mac::run(&url, library);
    }
    Ok(())
}
fn serve(
    server: Server,
    host: String,
    token: String,
    library: std::sync::Arc<std::sync::Mutex<Library>>,
) {
    let active = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for req in server.incoming_requests() {
        if let Some(key) = req.url().strip_prefix("/media/") {
            use std::sync::atomic::Ordering::SeqCst;
            let same_host = req
                .headers()
                .iter()
                .any(|h| h.field.equiv("Host") && h.value.as_str() == host);
            let file = if same_host
                && matches!(req.method(), Method::Get | Method::Head)
                && active.load(SeqCst) < 8
            {
                library.lock().unwrap().media(key)
            } else {
                None
            };
            if let Some((mime, file, size)) = file {
                let active = active.clone();
                active.fetch_add(1, SeqCst);
                std::thread::spawn(move || {
                    stream(req, mime, file, size);
                    active.fetch_sub(1, SeqCst);
                });
            } else {
                let _ = req.respond(Response::empty(404));
            }
            continue;
        }
        if matches!(req.url(), "/download" | "/imdb" | "/copy" | "/import") {
            use std::sync::atomic::Ordering::SeqCst;
            if active.load(SeqCst) >= 8 {
                let _ = req.respond(Response::empty(503));
                continue;
            }
            let (active, library, host, token) =
                (active.clone(), library.clone(), host.clone(), token.clone());
            active.fetch_add(1, SeqCst);
            std::thread::spawn(move || {
                respond(req, &host, &token, &library);
                active.fetch_sub(1, SeqCst);
            });
        } else {
            respond(req, &host, &token, &library)
        }
    }
}
fn respond(mut req: Request, host: &str, token: &str, library: &std::sync::Mutex<Library>) {
    let (status, mime, data) = match handle(&mut req, host, token, library) {
        Some((mime, data)) => (200, mime, data),
        None => (400, "text/plain", vec![]),
    };
    let mut resp = Response::from_data(data).with_status_code(status);
    for (name,value) in [("Content-Type",mime),("Cache-Control","no-store"),("X-Content-Type-Options","nosniff"),("Referrer-Policy","no-referrer"),("Content-Security-Policy","default-src 'none'; media-src 'self' blob:; frame-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self' https://pipedapi.ducks.party https://openlibrary.org https://api.tvmaze.com https://en.wikipedia.org; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")]{
 resp.add_header(Header::from_bytes(name,value).unwrap());
 }
    let _ = req.respond(resp);
}

fn stream(req: Request, mime: &str, mut file: std::fs::File, size: u64) {
    use std::io::{Seek, SeekFrom};
    let range = req.headers().iter().find(|h| h.field.equiv("Range"));
    let bounds = range
        .map(|h| byte_range(h.value.as_str(), size))
        .unwrap_or(Some((0, size - 1)));
    let Some((start, end)) = bounds else {
        let _ =
            req.respond(Response::empty(416).with_header(
                Header::from_bytes("Content-Range", format!("bytes */{size}")).unwrap(),
            ));
        return;
    };
    if file.seek(SeekFrom::Start(start)).is_err() {
        let _ = req.respond(Response::empty(500));
        return;
    }
    let len = end - start + 1;
    let mut headers = vec![];
    for (name, value) in [
        ("Content-Type", mime),
        ("Accept-Ranges", "bytes"),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
        ("Content-Security-Policy", "default-src 'none'; sandbox"),
    ] {
        headers.push(Header::from_bytes(name, value).unwrap());
    }
    let status = if range.is_some() {
        headers.push(
            Header::from_bytes("Content-Range", format!("bytes {start}-{end}/{size}")).unwrap(),
        );
        206
    } else {
        200
    };
    let _ = req.respond(Response::new(
        tiny_http::StatusCode(status),
        headers,
        file.take(len),
        Some(len as usize),
        None,
    ));
}
fn byte_range(text: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = text.strip_prefix("bytes=")?.split_once('-')?;
    let start = if a.is_empty() {
        size.saturating_sub(b.parse().ok()?)
    } else {
        a.parse().ok()?
    };
    let end = if b.is_empty() || a.is_empty() {
        size - 1
    } else {
        b.parse::<u64>().ok()?.min(size - 1)
    };
    (start <= end).then_some((start, end))
}
#[test]
fn media_ranges() {
    assert_eq!(byte_range("bytes=0-1", 20), Some((0, 1)));
    assert_eq!(byte_range("bytes=3-", 20), Some((3, 19)));
    assert_eq!(byte_range("bytes=-4", 20), Some((16, 19)));
    assert_eq!(byte_range("bytes=20-", 20), None);
}

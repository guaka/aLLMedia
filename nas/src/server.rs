use crate::folders::{Catalog, Command};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    io::{self, Read, Seek, SeekFrom},
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use subtle::ConstantTimeEq;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

struct App {
    catalog: Mutex<Catalog>,
    address: SocketAddr,
    auth: Option<String>,
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name, value).unwrap()
}

fn field<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

fn send(req: Request, response: Response<impl Read>) -> io::Result<()> {
    req.respond(response
        .with_header(header("X-Content-Type-Options", "nosniff"))
        .with_header(header("Cross-Origin-Resource-Policy", "same-origin"))
        .with_header(header("Referrer-Policy", "no-referrer"))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("Content-Security-Policy",
            "default-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; form-action 'none'")))
}

fn error(req: Request, status: u16) -> io::Result<()> {
    send(req, Response::empty(StatusCode(status)))
}

fn range(value: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = value.strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (start, end) = if a.is_empty() {
        (size.saturating_sub(b.parse().ok()?), last)
    } else {
        (
            a.parse().ok()?,
            if b.is_empty() {
                last
            } else {
                last.min(b.parse().ok()?)
            },
        )
    };
    (start <= end).then_some((start, end))
}

impl App {
    fn handle(&self, mut req: Request) -> io::Result<()> {
        let host = field(&req, "Host").unwrap_or("");
        if self.address.ip().is_loopback()
            && host != self.address.to_string()
            && host != format!("localhost:{}", self.address.port())
        {
            return error(req, 403);
        }
        if let Some(expected) = &self.auth {
            let actual = field(&req, "Authorization").unwrap_or("");
            if !bool::from(actual.as_bytes().ct_eq(expected.as_bytes())) {
                return send(
                    req,
                    Response::empty(StatusCode(401)).with_header(header(
                        "WWW-Authenticate",
                        "Basic realm=\"aLLMedia\", charset=\"UTF-8\"",
                    )),
                );
            }
        }
        if req.method() == &Method::Post && req.url() == "/api" {
            if field(&req, "X-Allmedia") != Some("1")
                || req.body_length().unwrap_or(usize::MAX) > 8192
            {
                return error(req, 403);
            }
            let command = serde_json::from_reader::<_, Command>(req.as_reader().take(8193));
            let result = command
                .ok()
                .and_then(|op| self.catalog.lock().ok()?.run(op));
            let Some(data) = result else {
                return error(req, 400);
            };
            return send(
                req,
                Response::from_string(data.to_string())
                    .with_header(header("Content-Type", "application/json")),
            );
        }
        if !matches!(req.method(), Method::Get | Method::Head) {
            return error(req, 405);
        }
        if let Some(id) = req.url().strip_prefix("/media/") {
            let opened = self.catalog.lock().ok().and_then(|c| c.library.stream(id));
            let Some((mut file, mime, size)) = opened else {
                return error(req, 404);
            };
            let mut headers = vec![
                header("Accept-Ranges", "bytes"),
                header("Content-Type", mime),
            ];
            if mime == "application/epub+zip" {
                headers.push(header(
                    "Content-Disposition",
                    "attachment; filename=\"book.epub\"",
                ));
            }
            let (code, len) = if let Some(value) = field(&req, "Range") {
                let Some((start, end)) = range(value, size) else {
                    return send(
                        req,
                        Response::empty(StatusCode(416))
                            .with_header(header("Content-Range", &format!("bytes */{size}"))),
                    );
                };
                file.seek(SeekFrom::Start(start))?;
                headers.push(header(
                    "Content-Range",
                    &format!("bytes {start}-{end}/{size}"),
                ));
                (206, end - start + 1)
            } else {
                (200, size)
            };
            return send(
                req,
                Response::new(
                    StatusCode(code),
                    headers,
                    file.take(len),
                    usize::try_from(len).ok(),
                    None,
                )
                .with_chunked_threshold(usize::MAX),
            );
        }
        let (mime, body) = match req.url() {
            "/" => (
                "text/html; charset=utf-8",
                include_str!("../web/index.html"),
            ),
            "/app.js" => (
                "text/javascript; charset=utf-8",
                include_str!("../web/app.js"),
            ),
            "/style.css" => ("text/css; charset=utf-8", include_str!("../web/style.css")),
            _ => return error(req, 404),
        };
        send(
            req,
            Response::from_string(body).with_header(header("Content-Type", mime)),
        )
    }
}

pub fn serve(
    bind: SocketAddr,
    catalog: Catalog,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let password = std::env::var("ALLMEDIA_PASSWORD").ok();
    if password.as_ref().is_some_and(|p| p.len() < 12)
        || (!bind.ip().is_loopback() && password.is_none())
    {
        return Err("Set ALLMEDIA_PASSWORD to at least 12 characters for LAN access".into());
    }
    let auth = password.map(|p| format!("Basic {}", STANDARD.encode(format!("allmedia:{p}"))));
    let server = Arc::new(Server::http(bind)?);
    let address = server.server_addr().to_ip().unwrap();
    let app = Arc::new(App {
        catalog: Mutex::new(catalog),
        address,
        auth,
    });
    println!("aLLMedia http://{address}/ (read-only)");
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let app = app.clone();
            let server = server.clone();
            scope.spawn(move || {
                for request in server.incoming_requests() {
                    let _ = app.handle(request);
                }
            });
        }
    });
    Ok(())
}

#[test]
fn media_ranges() {
    assert_eq!(range("bytes=2-8", 5), Some((2, 4)));
    assert_eq!(range("bytes=-3", 5), Some((2, 4)));
    assert_eq!(range("bytes=0-", 5), Some((0, 4)));
    for bad in ["bytes=0-1,2-3", "bytes=-0", "bytes=5-", "bytes=3-1", "bad"] {
        assert_eq!(range(bad, 5), None);
    }
}

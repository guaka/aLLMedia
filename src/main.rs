use media_finder::Library;
use std::io::Read;
use tiny_http::{Header, Method, Request, Response, Server};

fn handle(
    req: &mut Request,
    host: &str,
    token: &str,
    library: &Library,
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
        (&Method::Post, path @ ("/search" | "/status")) => {
            // Browsers cannot issue this custom header cross-origin without a successful preflight.
            if header("Origin") != Some(format!("http://{host}").as_str())
                || header("X-Media-Finder") != Some(token)
                || req.body_length()? > 1024
            {
                return None;
            }
            let v = if path == "/status" {
                library.status()
            } else {
                let mut body = String::new();
                req.as_reader().take(1025).read_to_string(&mut body).ok()?;
                library.query(&body)?
            };
            Some(("application/json", serde_json::to_vec(&v).ok()?))
        }
        _ => None,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let library = Library::load(std::env::args().skip(1).collect())?;
    let server = Server::http("127.0.0.1:0")?;
    let host = server.server_addr().to_string();
    let mut random = [0u8; 32];
    getrandom::getrandom(&mut random)?;
    let token: String = random.iter().map(|b| format!("{b:02x}")).collect();
    println!("Media Finder  http://{host}/#{token}");
    for mut req in server.incoming_requests() {
        let (status, mime, data) = match handle(&mut req, &host, &token, &library) {
            Some((mime, data)) => (200, mime, data),
            None => (400, "text/plain", vec![]),
        };
        let mut resp = Response::from_data(data).with_status_code(status);
        for (name,value) in [("Content-Type",mime),("Cache-Control","no-store"),("X-Content-Type-Options","nosniff"),("Referrer-Policy","no-referrer"),("Content-Security-Policy","default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")]{
 resp.add_header(Header::from_bytes(name,value).unwrap());
 }
        let _ = req.respond(resp);
    }
    Ok(())
}

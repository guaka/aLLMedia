mod folders;
mod server;

use folders::Catalog;
use std::{env, net::SocketAddr, path::PathBuf};

const HELP: &str = "aLLMedia · read-only media server
  allmedia serve  --dir /media/books --dir /media/audio [--browse /mnt] [--bind 127.0.0.1:8787]
  allmedia search --dir /media --query 'blue sky' [--kind music] [--offset 0]

--dir indexes a directory recursively. Positional paths work too.
--browse authorizes a directory tree for the web folder picker.
Set ALLMEDIA_PASSWORD (at least 12 characters) for HTTP Basic user allmedia.
Non-loopback listeners require a password. Use TLS or a secure tunnel.";

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_default();
    if matches!(command.as_str(), "" | "-h" | "--help") {
        println!("{HELP}");
        return Ok(());
    }
    let mut dirs = Vec::new();
    let mut roots = Vec::new();
    let mut bind: SocketAddr = "127.0.0.1:8787".parse()?;
    let mut query = String::new();
    let mut kind = "any".to_owned();
    let mut offset = 0;
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or("Missing flag value");
        match flag.as_str() {
            "--dir" => dirs.push(PathBuf::from(value()?)),
            "--browse" if command == "serve" => roots.push(PathBuf::from(value()?)),
            "--bind" if command == "serve" => bind = value()?.parse()?,
            "--query" if command == "search" => query = value()?,
            "--kind" if command == "search" => kind = value()?,
            "--offset" if command == "search" => offset = value()?.parse()?,
            path if !path.starts_with('-') => dirs.push(PathBuf::from(path)),
            _ => return Err(HELP.into()),
        }
    }
    if dirs.is_empty() && roots.is_empty() {
        return Err(HELP.into());
    }
    let catalog = Catalog::new(dirs, roots)?;
    match command.as_str() {
        "serve" => server::serve(bind, catalog),
        "search" => {
            let mut rows = catalog
                .library
                .browse(&kind, &query, offset)
                .ok_or("Invalid query or kind")?;
            for item in rows["items"].as_array_mut().unwrap() {
                item.as_object_mut().unwrap().remove("media");
            }
            println!("{rows}");
            Ok(())
        }
        _ => Err(HELP.into()),
    }
}

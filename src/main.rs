#![cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod books;
#[cfg(unix)]
mod archive;
#[cfg(unix)]
mod torrents;
mod catalogs;
mod imdb;
#[cfg(unix)]
mod providers;
mod saved;
use media_finder::storage;
#[cfg(unix)]
mod desktop;
#[cfg(all(test, unix))]
#[path = "../tests/desktop/session.rs"]
mod session;
#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let library = media_finder::Library::load_for_desktop(std::env::args().skip(1).collect())?;
    mac::run(library);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The aLLMedia desktop app requires macOS. The Rust library is available on Linux.");
    std::process::exit(1);
}

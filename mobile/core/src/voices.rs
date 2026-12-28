use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

const MULTI: &str = "f8a1cdcd2cb51cf7522ba8f55af899854060fce86fef7952430298f7ced56c4d";
const PORTUGAL: &str = "f5da74ad31f92d0df81489ea1790026d1e788c30f37c6ae9d14e51e467f99053";

// Only private, completed copies from the picker are passed here. Authenticate
// the whole archive before letting either the zip reader or engine inspect it.
pub fn install(source: &Path, root: &Path) -> Option<&'static str> {
    let mut file = fs::File::open(source).ok()?;
    if file.metadata().ok()?.len() > 350_000_000 {
        return None;
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash).ok()?;
    let (dest, name) = match format!("{:x}", hash.finalize()).as_str() {
        MULTI => (root.to_owned(), "Multilingual"),
        PORTUGAL if root.join("tokens.txt").is_file() => (root.join("pt"), "Portugal"),
        PORTUGAL => return Some("Install multi.amvoice first"),
        _ => return None,
    };
    if dest.exists() {
        return Some("Already installed");
    }
    let stage = dest.with_extension("installing");
    if stage.exists() {
        fs::remove_dir_all(&stage).ok()?;
    }
    let mut archive = zip::ZipArchive::new(file).ok()?;
    if archive.extract(&stage).is_err() || fs::rename(&stage, &dest).is_err() {
        let _ = fs::remove_dir_all(stage);
        return None;
    }
    Some(name)
}

#[test]
fn rejects_unknown_input_before_extraction() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(install(&path, &path).is_none());
}

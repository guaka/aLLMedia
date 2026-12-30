//! Trusted capability information only. No library rows, credentials or book text.
pub const SPEECH: &str = "Kokoro is an optional offline EPUB speech plugin. It needs no account or language model. The multilingual pack covers English, Italian, Spanish, French and Brazilian Portuguese. European Portuguese needs the additional pt.amvoice pack. Speech is not available for PDFs.";

pub fn desktop() -> String {
    format!("{SPEECH} On a Mac use a Kokoro-enabled build, install the packs using the plugin setup script, then open an EPUB and choose a voice and Read aloud. Plex and Music Assistant are separate optional music connections in Settings. YouTube via Piped supplies metadata only. BitTorrent is unavailable.")
}

pub fn mobile(status: &str, question: &str) -> String {
    let speech = match status {
        "empty" => "In an EPUB tap Kokoro, then Import .amvoice and choose multi.amvoice first.",
        "multi" => "The multilingual pack is installed. Import pt.amvoice for Portugal.",
        "pt" => "Both packs are installed, including Portugal.",
        _ => "This build has no Kokoro engine. Install a Kokoro-enabled build before adding voices.",
    };
    let q = question.to_lowercase();
    if ["plex","music assistant","spotify","youtube","torrent","sync"].iter().any(|k| q.contains(k)) {
        return "Mobile reads local copies only. Plex and Music Assistant are optional Mac music providers. YouTube provides title metadata on Mac. BitTorrent and automatic sync are unavailable.".into();
    }
    if ["import","library","remove","storage"].iter().any(|k| q.contains(k)) &&
        !["voice","speech","kokoro","pack"].iter().any(|k| q.contains(k)) {
        return "Choose Import in Library to copy books, music or videos from Files. Duplicate names are skipped. Remove deletes only the app copy. EPUBs and recordings resume locally.".into();
    }
    format!("{speech} {SPEECH} In the EPUB voice menu choose the voice and speed, then Read aloud. Use Pause, Resume or Stop. Remove voice packs frees speech storage.")
}

#[test]
fn capabilities_are_explicit() {
    assert!(mobile("off", "voices").contains("no Kokoro"));
    assert!(mobile("empty", "voices").contains("multi.amvoice first"));
    assert!(mobile("multi", "Portuguese").contains("Import pt.amvoice"));
    assert!(mobile("pt", "Plex").contains("Mac"));
    assert!(mobile("empty", "import books").contains("Library"));
    assert!(mobile("empty", "import voice pack").contains("multi.amvoice"));
    assert!(desktop().contains("optional"));
}

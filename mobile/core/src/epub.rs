use roxmltree::Document;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::Path,
};

fn chapter_path(base: &Path, href: &str) -> Option<String> {
    let href = percent_encoding::percent_decode_str(href.split('#').next()?)
        .decode_utf8()
        .ok()?;
    let mut path = base.to_owned();
    for part in Path::new(href.as_ref()).components() {
        use std::path::Component::*;
        match part {
            Normal(name) => path.push(name),
            CurDir => (),
            ParentDir if path.pop() => (),
            _ => return None,
        }
    }
    path.into_os_string().into_string().ok()
}

fn blocks(
    node: roxmltree::Node,
    text: &mut String,
    output: &mut Vec<String>,
    depth: usize,
) -> Option<()> {
    if depth > 80 || output.len() > 100_000 {
        return None;
    }
    if node.is_text() {
        text.push_str(node.text()?);
        return Some(());
    }
    let tag = node.tag_name().name();
    if node.has_attribute("hidden") || matches!(tag, "script" | "style" | "noscript" | "svg") {
        return Some(());
    }
    if tag == "br" {
        text.push('\n');
    }
    let block = matches!(
        tag,
        "body" | "div" | "p" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
    );
    let flush = |text: &mut String, output: &mut Vec<String>| {
        if block {
            if !text.trim().is_empty() {
                output.push(text.trim().to_owned());
            }
            text.clear();
        }
    };
    flush(text, output);
    for child in node.children() {
        blocks(child, text, output, depth + 1)?;
    }
    flush(text, output);
    Some(())
}

// Only read the package and spine documents. Never extract paths or load external resources.
pub(super) fn read(path: &str) -> Option<String> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > 64 << 20 {
        return None;
    }
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let mut budget: u64 = 12 << 20;
    let mut read = |name: &str| {
        let mut xml = String::new();
        archive
            .by_name(name)
            .ok()?
            .take(1 + budget.min(2 << 20))
            .read_to_string(&mut xml)
            .ok()?;
        if xml.len() > 2 << 20 {
            return None;
        }
        budget = budget.checked_sub(xml.len() as u64)?;
        Some(xml)
    };
    let container = read("META-INF/container.xml")?;
    let doc = Document::parse(&container).ok()?;
    let package = doc
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))?
        .attribute("full-path")?;
    let base = Path::new(package).parent()?;
    let xml = read(package)?;
    let doc = Document::parse(&xml).ok()?;
    let manifest: HashMap<_, _> = doc
        .descendants()
        .filter(|n| n.has_tag_name("item"))
        .filter_map(|n| Some((n.attribute("id")?, n.attribute("href")?)))
        .collect();
    let mut paragraphs = vec![];
    let mut visited = HashSet::new();
    for (i, item) in doc
        .descendants()
        .filter(|n| n.has_tag_name("itemref"))
        .enumerate()
    {
        if i >= 2000 {
            return None;
        }
        let href = manifest.get(item.attribute("idref")?)?;
        let name = chapter_path(base, href)?;
        if !visited.insert(name.clone()) {
            continue;
        }
        let page = read(&name)?;
        let doc = Document::parse(&page).ok()?;
        let body = doc.descendants().find(|n| n.has_tag_name("body"))?;
        blocks(body, &mut String::new(), &mut paragraphs, 0)?;
    }
    if paragraphs.is_empty() {
        return None;
    }
    serde_json::to_string(&paragraphs).ok()
}

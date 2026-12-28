import { unzipSync, strFromU8 } from "fflate";

// Parse XML off-document. Only text crosses into the reader UI.
export function chapters(bytes) {
  if (bytes.length > 32 * 1024 * 1024) throw Error("EPUB exceeds 32 MB.");
  let count = 0,
    total = 0;
  const files = unzipSync(bytes, {
    filter(f) {
      if (++count > 5000) throw Error("Too many files");
      if (!/\.(?:opf|xml|x?html?|xht)$/i.test(f.name)) return false;
      const size = f.compression ? f.originalSize : f.size;
      if (size > 4 * 1024 * 1024 || (total += size) > 24 * 1024 * 1024)
        throw Error("Too much text");
      return true;
    },
  });
  function xml(path) {
    if (!files[path]) throw Error("Missing file");
    const text = strFromU8(files[path]);
    if (/<!ENTITY/i.test(text)) throw Error("Unsupported entity");
    const doc = new DOMParser().parseFromString(
      text.replaceAll("&nbsp;", "&#160;"),
      "application/xml",
    );
    if (doc.querySelector("parsererror")) throw Error("Malformed XML");
    return doc;
  }
  const opf = xml("META-INF/container.xml")
    .querySelector("rootfile")
    .getAttribute("full-path");
  const pkg = xml(opf);
  const manifest = new Map(
    Array.from(pkg.querySelectorAll("manifest item"), (node) => [
      node.id,
      node.getAttribute("href"),
    ]),
  );
  const result = [],
    seen = new Set();
  for (const ref of pkg.querySelectorAll("spine itemref")) {
    const href = manifest.get(ref.getAttribute("idref"));
    if (!href) continue;
    const path = decodeURIComponent(
      new URL(href, "https://epub.invalid/" + opf).pathname.slice(1),
    );
    if (!files[path] || seen.has(path)) continue;
    seen.add(path);
    const body = xml(path).querySelector("body");
    if (!body) continue;
    body
      .querySelectorAll("script,style,svg,iframe,object,form,nav,[hidden]")
      .forEach((n) => n.remove());
    const blocks = textBlocks(body);
    if (blocks.length)
      result.push({
        label: (blocks.find((b) => b.heading) || blocks[0]).text
          .replace(/\s+/g, " ")
          .slice(0, 85),
        blocks,
      });
  }
  if (!result.length) throw Error("No readable chapters");
  return result;
}

// EPUB authors often put prose directly in divs or alongside nested
// paragraphs. Collect each text node once, flushing at block boundaries.
const block =
  /^(?:body|section|article|aside|header|footer|main|div|h[1-6]|p|pre|li|ul|ol|blockquote|dl|dt|dd|td|th|figure|figcaption|address|hr)$/;
function textBlocks(body) {
  const blocks = [];
  let buffer = "";
  function flush(heading) {
    const text = buffer.trim();
    if (text) blocks.push({ heading, text });
    buffer = "";
  }
  function visit(node, heading = false) {
    if (
      node.nodeType === Node.TEXT_NODE ||
      node.nodeType === Node.CDATA_SECTION_NODE
    ) {
      buffer += node.data;
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    if (node.localName === "br") {
      buffer += "\n";
      return;
    }
    const boundary = block.test(node.localName);
    if (boundary) flush(heading);
    const inHeading = heading || /^h[1-6]$/.test(node.localName);
    for (const child of node.childNodes) visit(child, inHeading);
    if (boundary) flush(inHeading);
  }
  visit(body);
  return blocks;
}

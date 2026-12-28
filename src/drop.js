export function localFile(file, path = file.webkitRelativePath || file.name) {
  if (!file.size || path.split("/").some((part) => part.startsWith(".")))
    return;
  const ext = file.name.split(".").pop().toLowerCase();
  const kind = /^(wav|mp3|m4a|flac|ogg)$/.test(ext)
    ? "music"
    : /^(mp4|webm|mov|m4v|mkv)$/.test(ext)
      ? /\bs\d+e\d+|season[ _-]?\d+/i.test(path)
        ? "series"
        : "movie"
      : /^(epub|pdf)$/.test(ext)
        ? "book"
        : null;
  if (!kind) return;
  return {
    file,
    title: path.split("/").slice(-3).join(" · "),
    kind,
    detail: ext.toUpperCase() + " · On this device",
  };
}
export async function collectDrop(transfer) {
  // Capture handles synchronously, while the browser grants drop access.
  const entries = Array.from(
    transfer.items || [],
    (i) => i.webkitGetAsEntry?.() || i.getAsFile?.(),
  ).filter(Boolean);
  if (!entries.length) entries.push(...Array.from(transfer.files));
  const result = [];
  let count = 0,
    skipped = 0;
  async function visit(entry, base = "", depth = 0) {
    if (++count > 50000)
      throw Error("This folder exceeds 50,000 entries. Drop a smaller folder.");
    if (depth > 24 || entry.name.startsWith(".")) return;
    if (entry.isDirectory) {
      const reader = entry.createReader();
      while (true) {
        const batch = await new Promise((ok, fail) =>
          reader.readEntries(ok, fail),
        );
        if (!batch.length) return;
        for (const child of batch)
          await visit(child, base + entry.name + "/", depth + 1);
      }
    }
    try {
      const file = entry.isFile
        ? await new Promise((ok, fail) => entry.file(ok, fail))
        : entry;
      const item = localFile(file, base + file.name);
      if (item) result.push(item);
    } catch {
      skipped++;
    }
  }
  for (const entry of entries) await visit(entry);
  return { items: result, skipped };
}

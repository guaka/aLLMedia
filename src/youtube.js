// Treat remote metadata as plain text. Never follow URLs supplied by a provider.
export function searchTerms(input) {
  return input
    .trim()
    .replace(/^(?:play|listen to|put on)\s+(?:some\s+)?/i, "")
    .replace(/\s+on youtube$/i, "")
    .replace(/^["“](.+)["”]$/, "$1")
    .trim();
}

export async function titles(query, signal) {
  const url = new URL("https://pipedapi.ducks.party/search");
  url.searchParams.set("q", query);
  url.searchParams.set("filter", "videos");
  const data = await fetchJson(url, signal);
  return parseTitles(data);
}
export async function fetchJson(url, signal) {
  const response = await fetch(url, {
    signal,
    credentials: "omit",
    referrerPolicy: "no-referrer",
    redirect: "error",
    cache: "no-store",
  });
  if (!response.ok || !response.body) throw Error();
  const reader = response.body.getReader(),
    decoder = new TextDecoder();
  let bytes = 0,
    json = "";
  while (true) {
    const { value, done } = await reader.read();
    if (done) break;
    bytes += value.length;
    if (bytes > 1048576) {
      await reader.cancel();
      throw Error();
    }
    json += decoder.decode(value, { stream: true });
  }
  return JSON.parse(json + decoder.decode());
}
function parseTitles(data) {
  const found = new Map();
  for (const item of data.items) {
    if (
      item?.type !== "stream" ||
      typeof item.title !== "string" ||
      typeof item.url !== "string"
    )
      continue;
    const id = /^\/watch\?v=([\w-]{11})(?:&|$)/.exec(item.url)?.[1];
    if (!id || found.has(id)) continue;
    found.set(id, {
      video: id,
      title: item.title.slice(0, 240),
      author:
        typeof item.uploaderName === "string"
          ? item.uploaderName.slice(0, 120)
          : "YouTube",
    });
    if (found.size === 10) break;
  }
  return [...found.values()];
}

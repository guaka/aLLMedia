// Route local commands before any provider sees a query. Replies are never
// evaluated as commands or submitted to providers.
export function route(message, refined) {
  const s = message
    .toLowerCase()
    .replaceAll("’", "'")
    .trim()
    .replace(/[.!?]+$/, "")
    .replace(/^(?:(?:can|could|would) you |please )+/, "")
    .replace(/ please$/, "");
  if (refined || /^(?:local|search|find):/.test(s)) return "search";
  if (/^(help|what can you do|how do i use this|commands)$/.test(s))
    return "help";
  if (
    /^(pause|stop|resume|continue|play|next|previous|skip)( (the )?(music|song|track|one|video|playback|it))?$/.test(
      s,
    )
  )
    return s.split(" ")[0];
  if (/^(what('s| is) playing|now playing|what am i listening to)$/.test(s))
    return "playing";
  const specific = s.match(
    /^(?:play|watch|listen to) (?:the )?(?:number |result )?(first|second|third|fourth|fifth|last|[1-9]\d?)(?: one| track| result| song)?$/,
  );
  if (specific) return specific[1];
  if (
    /^(?:play|watch|read|listen to|put on|find|search for|look up|show me|get me)\s/.test(
      s,
    )
  )
    return "search";
  if (
    /^(?:chat:|ask:|hello|hi|hey|thanks|help|explain|recommend|suggest|tell|summarize|summarise|compare|describe|give me|why|when|who|which|where|how|what|is|are|do|does|can|could|would|should|did|i |i'm|let's|more like|something like|similar to|another one|any other|any recommendations|download|delete|share|send|open|save|add|shuffle|turn|repeat|make|please|yes|no)\b/i.test(
      s,
    ) ||
    /^(ask|chat):/i.test(s) ||
    /\?$/.test(message) ||
    s.split(/\s+/).length > 9
  )
    return "chat";
  return "search";
}
export function localReply(text, items) {
  const first = items.find((i) => i.detail) || items[0];
  if (/^(hi|hello|hey)\b/i.test(text))
    return "Hi! Tell me a title or artist, or ask me what to play.";
  if (!first)
    return "I can help with a title, an artist or playback. Try “Find Dune” or drop a music folder here.";
  if (/recommend|suggest|which|another|what should/i.test(text))
    return (
      "From the available results, try " +
      first.title +
      (first.detail ? " — " + first.detail : "") +
      "."
    );
  return (
    "The first match is " +
    first.title +
    (first.detail ? " — " + first.detail : "") +
    ". I need the local model for a longer explanation."
  );
}
export function matchMedia(hit, items, kind = "music") {
  if (hit.attached) return hit.attached;
  const clean = (s) =>
    s
      .toLowerCase()
      .normalize("NFKC")
      .replace(/\.(mp3|wav|flac|ogg|m4a|mp4|mov|webm|m4v|mkv)$/i, "")
      .replace(/\b(official (music )?video|official audio|lyrics)\b/g, "")
      .replace(/[^\p{L}\p{N}]+/gu, " ")
      .trim();
  const title = clean(hit.title);
  if (!title) return;
  const matches = items.filter(
    (i) =>
      i.kind === kind &&
      (i.file || i.media) &&
      [i.title, i.title.split(" · ").pop(), i.file?.name]
        .filter(Boolean)
        .some((name) => clean(name) === title),
  );
  return matches.length === 1 ? matches[0] : null;
}

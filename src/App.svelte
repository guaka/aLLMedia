<script>
  import Reader from "./Reader.svelte";
  import { chapters } from "./epub.js";
  let reading = $state.raw(null);
  import { onMount, tick } from "svelte";
  import { providers, intent, lookup, link, followUp } from "./catalogs.js";
  import { route, matchMedia, localReply } from "./conversation.js";
  import { collectDrop } from "./drop.js";
  let dropActive = $state(false),
    feedback = $state(""),
    player;
  let status = $state({}),
    q = $state(""),
    turns = $state([]),
    initial = $state(null),
    error = $state(""),
    playing = $state(null),
    picked = $state([]);
  let pending = new Set(),
    editor,
    serial = 0;
  function cancel() {
    for (const controller of pending) controller.abort();
    pending.clear();
  }
  async function fetchGroup(group, term) {
    const controller = new AbortController();
    pending.add(controller);
    const timer = setTimeout(() => controller.abort(), 8000);
    try {
      if (group.kind === "movie" && !preview) {
        try {
          const data = await post("/imdb", term);
          if (controller.signal.aborted) return;
          if (data.length) {
            group.name = "Movies · IMDb";
            group.items = data.map((r) => ({
              title: r.title,
              detail: [r.year, r.cast].filter(Boolean).join(" · "),
              dest: { imdb: r.id },
            }));
            return;
          }
        } catch {
          /* Wikipedia is the fallback catalog. */
        }
      }
      group.items = await lookup(group.kind, term, controller.signal);
    } catch {
      group.failed = true;
    } finally {
      pending.delete(controller);
      clearTimeout(timer);
      group.busy = false;
    }
  }
  async function openResult(dest) {
    if (!status.native) {
      window.open(link(dest), "_blank", "noopener,noreferrer");
      return;
    }
    try {
      await post("/external", dest);
    } catch {
      error = "Could not open this result in your browser.";
    }
  }
  let downloads = $state({});
  const destinations = {
    imdb: "IMDb",
    movie: "Wikipedia",
    book: "Open Library",
    series: "TVmaze",
  };
  async function downloadBook(hit) {
    if (downloads[hit.pg]) return;
    downloads[hit.pg] = true;
    error = "";
    feedback = "";
    try {
      const item = await post("/download", { pg: hit.pg, title: hit.title });
      mergeFiles([item]);
      feedback = item.title + " saved to aLLMedia.";
    } catch {
      error = "Could not save this EPUB. Check your connection and try again.";
    } finally {
      downloads[hit.pg] = false;
    }
  }
  async function openBook(item) {
    error = "";
    feedback = "Opening EPUB…";
    try {
      if (item.file?.size > 32 * 1024 * 1024) throw Error();
      const data = item.file
        ? await item.file.arrayBuffer()
        : await post("/epub", item.pg);
      const key = Array.from(
        new Uint8Array(await crypto.subtle.digest("SHA-256", data)),
        (b) => b.toString(16).padStart(2, "0"),
      ).join("");
      const position = preview
        ? JSON.parse(localStorage.getItem(key) || "null")
        : await post("/position", { key }).catch(() => null);
      reading = {
        title: item.title,
        key,
        position,
        chapters: chapters(new Uint8Array(data)),
      };
    } catch {
      error =
        "Could not read this EPUB. Choose an unencrypted text EPUB up to 32 MB.";
    } finally {
      feedback = "";
    }
  }
  function progressWriter(key) {
    return (position) => saveProgress(key, position);
  }
  async function saveProgress(key, position) {
    if (preview) localStorage.setItem(key, JSON.stringify(position));
    else await post("/position", { key, position });
  }
  function stop() {
    player?.pause();
    player = null;
    if (playing?.src?.startsWith("blob:")) URL.revokeObjectURL(playing.src);
    playing = null;
  }
  async function enrichVideo(hit) {
    if (!status.native) return;
    const source = playing;
    try {
      const info = await post("/youtube-info", hit.video);
      if (!info || playing !== source) return;
      const seconds = Math.floor(info.duration || 0);
      const duration = seconds
        ? Math.floor(seconds / 60) + "m " + (seconds % 60) + "s"
        : "";
      source.detail = [
        info.channel || hit.detail,
        duration,
        info.availability?.replaceAll("_", " "),
      ]
        .filter(Boolean)
        .join(" · ");
    } catch {
      /* The embedded player works independently of metadata. */
    }
  }
  function play(item) {
    stop();
    error = "";
    playing = {
      ...item,
      src: item.file ? URL.createObjectURL(item.file) : "/media/" + item.media,
    };
  }
  function playNow(node) {
    player = node;
    const source = playing;
    let last = 0,
      ready = false;
    const record = () => {
      if (!source.uid || !ready) return;
      last = Date.now();
      saveProgress(source.uid, {
        seconds: node.ended ? 0 : node.currentTime,
      }).catch(() => (error = "Could not save playback position."));
    };
    const update = () => {
      if (Date.now() - last > 5000) record();
    };
    async function start() {
      const pos = source.uid
        ? await post("/position", { key: source.uid }).catch(() => null)
        : null;
      if (player !== node) return;
      if (pos?.seconds && pos.seconds < node.duration)
        node.currentTime = pos.seconds;
      ready = true;
      node.play().catch(() => {});
    }
    node.addEventListener("pause", record);
    node.addEventListener("timeupdate", update);
    node.addEventListener("ended", record);
    window.addEventListener("pagehide", record);
    if (node.readyState >= 1 || !source.uid) start();
    else node.addEventListener("loadedmetadata", start, { once: true });
    return () => {
      record();
      window.removeEventListener("pagehide", record);
      node.removeEventListener("pause", record);
      node.removeEventListener("ended", record);
      node.removeEventListener("timeupdate", update);
      node.removeEventListener("loadedmetadata", start);
    };
  }
  function itemKey(i) {
    if (i.pg) return "book:" + i.pg;
    if (i.uid) return "saved:" + i.uid;
    return i.media || [i.title, i.file?.size, i.file?.lastModified].join("|");
  }
  function uniqueFiles(items) {
    return [...new Map(items.map((item) => [itemKey(item), item])).values()];
  }
  function mergeFiles(items) {
    const before = picked.length;
    picked = uniqueFiles([...picked, ...items]);
    return picked.length - before;
  }
  async function keep(item) {
    if (item.saving || item.saved) return;
    item.saving = true;
    error = "";
    feedback = "Saving " + item.title + "…";
    try {
      let saved;
      if (item.file) {
        const name = Array.from(new TextEncoder().encode(item.file.name), (b) =>
          b.toString(16).padStart(2, "0"),
        ).join("");
        const response = await fetch("/import", {
          method: "POST",
          headers: {
            "X-Media-Finder": token,
            "X-Media-Name": name,
            "X-Media-Kind": item.kind,
          },
          body: item.file,
        });
        if (!response.ok) throw Error();
        saved = await response.json();
      } else saved = await post("/copy", item.media);
      const old = itemKey(item);
      if (playing && itemKey(playing) === old) playing.uid = saved.uid;
      picked = picked.filter((i) => itemKey(i) !== old);
      Object.assign(item, saved, { file: undefined });
      mergeFiles([item]);
      feedback = saved.title + " saved to aLLMedia.";
    } catch {
      feedback = "";
      error =
        "Could not save this media file. Check its format and available disk space.";
    } finally {
      item.saving = false;
    }
  }
  async function drop(event) {
    event.preventDefault();
    dropActive = false;
    error = "";
    feedback = "Reading folder…";
    try {
      const { items, skipped } = await collectDrop(event.dataTransfer);
      const n = mergeFiles(items);
      feedback = items.length
        ? n +
          (n === 1 ? " new file · " : " new files · ") +
          picked.length +
          " available in this session"
        : "No supported files found.";
      if (skipped) feedback += " " + skipped + " unreadable.";
      for (const turn of turns.filter((t) => t.plan)) {
        turn.files = picked
          .filter((item) => matches(item, turn.plan))
          .slice(0, 100);
      }
    } catch (e) {
      feedback = "";
      error = e.message || "Unable to read this folder.";
    }
  }
  function matches(item, plan) {
    return (
      plan.kinds.includes(item.kind) &&
      plan.term
        .toLowerCase()
        .split(/\s+/)
        .every((word) => item.title.toLowerCase().includes(word))
    );
  }
  function save(item) {
    error = "";
    if (status.native && item.media) {
      post("/save", item.media)
        .then((saved) => {
          if (saved) feedback = "Copy saved.";
        })
        .catch(
          () =>
            (error = "Choose a new filename and keep the original extension."),
        );
      return;
    }
    const a = document.createElement("a");
    a.href = item.file
      ? URL.createObjectURL(item.file)
      : "/media/" + item.media;
    a.download =
      item.file?.name ||
      (item.saved && item.title) ||
      item.title.split(" · ").pop() + "." + item.detail.toLowerCase();
    a.click();
    if (item.file) setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  }
  function replyTurn(message) {
    const id = ++serial;
    turns.push({ id, message, answer: "Thinking locally…" });
    if (turns.length > 30) turns.shift();
    q = "";
    tick().then(() =>
      document.getElementById("turn" + id)?.scrollIntoView({ block: "start" }),
    );
    return turns[turns.length - 1];
  }
  async function respond(action, message, prev) {
    const results = prev ? prev.local?.items || [] : initial?.items || [];
    const playable = uniqueFiles([
      ...(prev ? prev.files : picked),
      ...results,
    ]).filter((i) => i.kind !== "book" && (i.file || i.media));
    const turn = replyTurn(message);
    if (action === "help") {
      turn.answer =
        "Ask me for a recommendation, search by title, or drop a folder here. Try “play the second one”, “pause”, “resume” or “what’s playing?”. Use local: before a title to skip online catalogs.";
      return;
    }
    if (action === "chat") {
      const options = [
        ...playable,
        ...(prev?.groups || []).flatMap((g) => g.items.slice(0, 3)),
        ...results,
      ];
      const fallback = localReply(message, options);
      if (!status.model) {
        turn.answer = fallback;
        return;
      }
      const context = JSON.stringify({
        recent: turns
          .slice(-4, -1)
          .map((t) => [t.message, t.answer?.slice(0, 160)]),
        results: options.slice(0, 6).map((i) => [i.title, i.detail]),
      }).slice(0, 560);
      try {
        const data = await post("/reply", { q: message, context });
        turn.answer = data.answer || fallback;
        turn.model = !!data.answer;
      } catch {
        turn.answer = fallback;
      }
      return;
    }
    if (action === "stop") {
      stop();
      turn.answer = "Playback stopped.";
      return;
    }
    if (action === "playing") {
      turn.answer = playing
        ? (player?.paused ? "Paused — " : "Playing — ") + playing.title
        : "Nothing is playing.";
      return;
    }
    if (
      playing?.kind === "youtube" &&
      ["pause", "resume", "continue", "play"].includes(action)
    ) {
      turn.answer = "Use the controls in the YouTube player.";
      return;
    }
    if (action === "pause") {
      player?.pause();
      turn.answer = playing
        ? "Paused " + playing.title + "."
        : "Nothing is playing.";
      return;
    }
    if (playing && ["resume", "continue", "play"].includes(action)) {
      try {
        await player.play();
        turn.answer = "Resumed " + playing.title + ".";
      } catch {
        turn.answer = "Press Play in the player to resume.";
      }
      return;
    }
    const current = playable.findIndex((i) =>
      i.file ? i.file === playing?.file : i.media === playing?.media,
    );
    const index =
      {
        first: 0,
        second: 1,
        third: 2,
        fourth: 3,
        fifth: 4,
        last: playable.length - 1,
        play: 0,
        next: current + 1,
        skip: current + 1,
        previous: current - 1,
      }[action] ?? Number(action) - 1;
    const item = playable[index];
    if (item) {
      play(item);
      turn.answer = "Selected " + item.title + ".";
    } else
      turn.answer = playable.length
        ? "Choose a number from 1 to " +
          playable.length +
          " among the playable local results."
        : "No playable matches. Drop a folder with the track or video here.";
  }
  function reset() {
    cancel();
    stop();
    turns = [];
    q = "";

    error = "";
    editor?.focus();
  }
  async function send(text = q) {
    const message = text.trim();
    if (!message) return;
    const prev = [...turns].reverse().find((t) => t.plan);
    const local = /^local:/i.test(message);
    const query = message
      .replace(
        /^(?:(?:can|could|would) you |please )+(?=play |watch |listen to |put on |find |search for )/i,
        "",
      )
      .replace(/^(local|search|find):\s*/i, "")
      .trim();
    if (!query) return;
    const plan = followUp(query, prev?.plan, "any");
    const action = route(message, plan.refined);
    if (action !== "search") return respond(action, message, prev);
    plan.private = local || (plan.refined && prev?.plan.private);
    const scope = plan.kinds.length === 1 ? plan.kinds[0] : "any";
    const groups = !plan.private
      ? plan.kinds.map((k) => ({
          ...providers[k],
          kind: k,
          items: [],
          busy: true,
          failed: false,
          expanded: false,
        }))
      : [];
    const files = picked.filter((item) => matches(item, plan)).slice(0, 100);
    if (prev) prev.collapsed = true;
    const id = ++serial;
    turns.push({
      id,
      message,
      plan,
      scope,
      groups,
      files,
      collapsed: false,
      local: null,
      failed: false,
    });
    if (turns.length > 30) turns.shift();
    const turn = turns[turns.length - 1];
    q = "";

    error = "";
    // Only the user's own words may trigger playback, never model or provider output.
    const normalized = plan.term.toLowerCase();
    const matchesLocal = (item) =>
      item.kind === "music" &&
      (item.media || item.file) &&
      item.title.toLowerCase().includes(normalized);
    const wantsMusic =
      !plan.refined &&
      plan.kinds.includes("music") &&
      normalized.length >= 3 &&
      (/^(play|listen to|put on)\s/i.test(query) ||
        normalized === query.toLowerCase());
    const direct =
      wantsMusic && [...files, ...(initial?.items || [])].find(matchesLocal);
    if (direct) play(direct);
    else if (!plan.refined && /^watch\s/i.test(query)) {
      const video = files.find(
        (i) => ["series", "movie"].includes(i.kind) && (i.file || i.media),
      );
      if (video) play(video);
    }
    for (const group of turn.groups) fetchGroup(group, plan.term);
    tick().then(() => {
      document.getElementById("turn" + id)?.scrollIntoView({ block: "start" });
      editor?.focus({ preventScroll: true });
    });
    try {
      turn.local = await post("/search", {
        q: plan.refined ? plan.term : query,
        kind: scope,
        ai: !!status.model,
      });
      if (
        wantsMusic &&
        !direct &&
        turns[turns.length - 1] === turn &&
        !playing
      ) {
        const track = turn.local.items.find(matchesLocal);
        if (track) play(track);
      }
    } catch {
      turn.failed = true;
    }
  }
  const kinds = {
    any: "All media",
    book: "Books",
    movie: "Movies",
    music: "Music",
    series: "Series",
  };
  const names = {
    book: "Book",
    movie: "Movie",
    music: "Music",
    series: "Series",
  };
  const paths = {
    book: "M3 5Q8 3 12 6Q16 3 21 5V20Q16 18 12 21Q8 18 3 20Z M12 6V21",
    movie: "M3 4H21V20H3Z M7 4V20 M17 4V20 M3 9H7 M17 9H21 M3 15H7 M17 15H21",
    music:
      "M9 17V6L20 3V15 M9 17a3.5 3 0 1 1-7 0a3.5 3 0 1 1 7 0 M20 15a3.5 3 0 1 1-7 0a3.5 3 0 1 1 7 0",
    series: "M3 6H21V19H3Z M8 22H16 M8 2L12 6L16 2",
  };
  import examples from "./examples.txt?raw";
  const preview = location.protocol === "file:";
  const token = preview
    ? null
    : location.hash.slice(1) || sessionStorage.getItem("access");
  if (!preview && location.hash) {
    history.replaceState(null, "", "/");
    sessionStorage.setItem("access", token);
  }
  async function post(url, data) {
    if (preview) {
      if (url === "/status") return { demo: true, model: false };
      const { term, kinds } = intent(data.q, data.kind);
      const words = term.toLowerCase().split(/\s+/);
      const items = examples
        .trim()
        .split("\n")
        .map((line) => {
          const [kind, title, detail] = line.split("|");
          return { kind, title, detail };
        })
        .filter(
          (item) =>
            kinds.includes(item.kind) &&
            words.every((word) =>
              (item.title + " " + item.detail).toLowerCase().includes(word),
            ),
        );
      return {
        items,
        plan: { title: term, kind: kinds.length === 1 ? kinds[0] : data.kind },
        used: false,
      };
    }
    const response = await fetch(url, {
      method: "POST",
      headers: { "X-Media-Finder": token, "Content-Type": "application/json" },
      body: JSON.stringify(data),
      keepalive: url === "/position",
    });
    if (!response.ok) throw Error();
    return url === "/epub" ? response.arrayBuffer() : response.json();
  }
  onMount(() => {
    (async () => {
      try {
        status = await post("/status", {});
        if (!preview)
          await post("/books", {})
            .then(mergeFiles)
            .catch(() => (error = "Could not load saved books."));

        if (!preview)
          await post("/saved", {})
            .then(mergeFiles)
            .catch(() => (error = "Could not load saved media."));
        initial = await post("/search", { q: "", kind: "any", ai: false });
      } catch {
        error = "Could not connect to local search. Close and reopen aLLMedia.";
      }
    })();
    return () => {
      cancel();
      stop();
    };
  });
</script>

{#if reading}
  <Reader
    book={reading}
    close={() => (reading = null)}
    save={progressWriter(reading.key)}
  />
{/if}

<svelte:window
  ondragover={(e) => {
    if (Array.from(e.dataTransfer.types).includes("Files")) {
      e.preventDefault();
      dropActive = true;
    }
  }}
  ondragleave={(e) => {
    if (!e.relatedTarget) dropActive = false;
  }}
  ondrop={drop}
/>
{#if dropActive}<div class="drop">Drop files or folders here</div>{/if}
{#snippet mediaActions(item)}
  <div class="actions track">
    <button class="action" onclick={() => play(item)}>
      {item.kind === "music" ? "▶ Play" : "Watch"}
    </button>
    {#if !preview && !item.saved}<button
        class="more"
        disabled={item.saving}
        onclick={() => keep(item)}
      >
        {item.saving ? "Saving…" : "Save to aLLMedia"}
      </button>{/if}
    {#if item.kind === "music" && (!status.native || item.media)}<button
        class="more"
        onclick={() => save(item)}
      >
        Save a copy
      </button>{/if}
  </div>
{/snippet}
<header>
  <strong>
    <span class="mark" aria-hidden="true">◩</span><span>
      a<span class="accent">LLM</span>edia
    </span>
  </strong><small>
    {picked.length ? picked.length + " added" : "Media assistant"}
  </small>
  <button class="more" onclick={reset}>New chat</button>
</header>
{#snippet mediaResult(local)}
  {#if local}
    <aside>{local.title}</aside>
    {@render mediaActions(local)}
  {/if}
{/snippet}
{#snippet trackResult(hit, local)}
  {#if !local}
    <div class="title-result">
      <div>
        <b>{hit.title}</b>
        <aside>{hit.detail}</aside>
      </div>
      {#if !preview && /^[A-Za-z0-9_-]{11}$/.test(hit.video)}
        <button
          class="track-play"
          aria-label={"Play " + hit.title + " on YouTube"}
          title="Play here with YouTube"
          onclick={() => {
            stop();
            error = "";
            playing = {
              kind: "youtube",
              title: hit.title,
              src:
                "https://www.youtube-nocookie.com/embed/" +
                hit.video +
                "?autoplay=1&playsinline=1",
            };
            enrichVideo(hit);
          }}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M8 5.5v13L19 12Z" fill="currentColor" />
          </svg>
        </button>
      {:else}<span>Title only</span>{/if}
    </div>
  {:else}
    <div class="track-result">
      <button
        class="track-play"
        aria-label={"Play " + hit.title}
        title={"Play " + local.title}
        onclick={() => play(local)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M8 5.5v13L19 12Z" fill="currentColor" />
        </svg>
      </button>
      <div>
        <b>{hit.title}</b>
        <aside>{hit.detail}</aside>
        <aside>
          {local.saved
            ? "Saved in aLLMedia"
            : "In your library · " + local.title}
        </aside>
      </div>
      <button
        class="track-download"
        disabled={local.saving}
        aria-label={(local.saved || preview
          ? "Save a copy of "
          : "Save to aLLMedia — ") + hit.title}
        title={local.saving
          ? "Saving…"
          : local.saved || preview
            ? "Save a copy"
            : "Save to aLLMedia"}
        onclick={() => (local.saved || preview ? save(local) : keep(local))}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path
            d="M12 3v12m-5-5 5 5 5-5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4"
          />
        </svg>
      </button>
    </div>
  {/if}
{/snippet}
{#snippet localRow(item)}
  <article>
    <div class={"icon " + item.kind}>
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d={paths[item.kind]} />
      </svg>
    </div>
    <div>
      <b>{item.title}</b>
      <aside>{item.detail}</aside>
    </div>
    {#if item.pg || item.file?.name.toLowerCase().endsWith(".epub")}<button
        class="action"
        onclick={() => openBook(item)}
      >
        Read EPUB
      </button>
    {:else if item.kind !== "book" && (item.file || item.media)}{@render mediaActions(
        item,
      )}
    {:else if item.kind === "music"}{@render mediaResult(
        matchMedia(item, picked),
      )}
    {:else}<span>{names[item.kind]}</span>{/if}
  </article>
{/snippet}
{#if !turns.length}
  <section>
    <div class="label">{status.demo ? "Sample library" : "Your library"}</div>
    <h1>What are you looking for?</h1>
    <p>Ask a question, search by title, or drop files and folders here.</p>
    <div class="suggestions">
      {#each ["Find the movie Dune", "Recommend a book", "What can you do?"] as example}
        <button class="action" onclick={() => send(example)}>{example}</button>
      {/each}
    </div>
  </section>
  {#each picked.slice(0, 100) as item}{@render localRow(item)}{/each}
  {#if initial}<details open={!status.demo}>
      <summary>
        {status.demo ? "Browse the eight samples" : "Browse local matches"}
      </summary>
      {#each initial.items as item}{@render localRow(item)}{/each}
    </details>{/if}
{/if}
{#each turns as turn (turn.id)}
  <div id={"turn" + turn.id} class="turn">
    <div class="question">{turn.message}</div>
    {#if turn.answer}<p class="reply">{turn.answer}</p>
      {#if turn.model}<aside>Qwen3 0.6B · Local reply</aside>{/if}
    {:else}
      <div class="row">
        <b>
          {turn.scope === "any" ? "Results" : kinds[turn.scope]} for “{turn.plan
            .term}”
        </b>
        <button class="more" onclick={() => (turn.collapsed = !turn.collapsed)}>
          {turn.collapsed ? "Show results" : "Collapse"}
        </button>
      </div>
      {#if !turn.collapsed}
        {#each turn.files as item}{@render localRow(item)}{/each}
        {#if turn.local}
          <div class="summary">
            {turn.local.items.length} local {turn.local.items.length === 1
              ? "match"
              : "matches"} · {turn.local.used
              ? "Qwen3 0.6B"
              : turn.local.fallback
                ? "Keyword fallback"
                : "Keyword search"}
          </div>
          {#each turn.local.items as item}{@render localRow(item)}{/each}
        {:else if turn.failed}<p>Local search failed. Try a shorter title.</p>
        {:else}<p>Checking your library…</p>{/if}
        {#if turn.groups.length}
          <div class="catalogs" aria-live="polite">
            {#each turn.groups as group}
              <div class="catalog" data-kind={group.kind}>
                <div class="row">
                  <b>{group.name}</b>
                  {#if group.search}<button
                      onclick={() =>
                        openResult({ [group.param]: turn.plan.term })}
                    >
                      Search {group.search} ↗
                    </button>{/if}
                </div>
                {#if group.busy}<p>Searching…</p>
                {:else if group.failed}<p>
                    Title lookup unavailable. Try again later.
                  </p>
                {:else if !group.items.length}<p>
                    No results for “{turn.plan.term}”.
                  </p>{/if}
                {#each group.items.slice(0, turn.groups.length === 1 || group.expanded ? 10 : 3) as hit}
                  <div class="hit">
                    {#if group.kind === "music"}
                      {@render trackResult(
                        hit,
                        matchMedia(
                          hit,
                          uniqueFiles([
                            ...picked,
                            ...(turn.local?.items || []),
                          ]),
                        ),
                      )}
                    {:else}
                      <b>{hit.title}</b>
                      <aside>{hit.detail}</aside>
                      <div class="actions">
                        {#if hit.pg}
                          {#if preview}
                            <button
                              class="action"
                              onclick={() => openResult({ read: hit.pg })}
                            >
                              Read on Project Gutenberg ↗
                            </button>
                          {/if}
                          {#if picked.some((i) => i.pg === hit.pg)}
                            <button
                              class="action"
                              onclick={() => openBook(hit)}
                            >
                              Read EPUB
                            </button>
                          {:else if !preview}
                            <button
                              class="action"
                              disabled={downloads[hit.pg]}
                              onclick={() => downloadBook(hit)}
                            >
                              {downloads[hit.pg]
                                ? "Downloading…"
                                : "Download EPUB"}
                            </button>
                          {/if}
                        {/if}
                        {#if group.kind === "movie" || group.kind === "series"}
                          {@render mediaResult(
                            matchMedia(
                              hit,
                              uniqueFiles([
                                ...picked,
                                ...(turn.local?.items || []),
                              ]),
                              group.kind,
                            ),
                          )}
                          <button
                            class="action"
                            onclick={() =>
                              openResult({
                                watch: hit.title.replace(/ \(.*film.*\)$/i, ""),
                              })}
                          >
                            Where to watch · JustWatch ↗
                          </button>
                        {/if}
                        {#if hit.dest}<button
                            class="more"
                            onclick={() => openResult(hit.dest)}
                          >
                            {destinations[Object.keys(hit.dest)[0]]} ↗
                          </button>{/if}
                      </div>
                    {/if}
                  </div>
                {/each}
                {#if turn.groups.length > 1 && group.items.length > 3}<button
                    class="more"
                    onclick={() => (group.expanded = !group.expanded)}
                  >
                    {group.expanded
                      ? "Show fewer"
                      : "Show all " + group.items.length}
                  </button>{/if}
              </div>
            {/each}
          </div>
        {/if}
        {#if turn.local && !turn.local.items.length && !turn.groups.length && !turn.files.length}
          <p>
            I couldn’t find that {status.demo
              ? "among the eight samples"
              : "in this folder"}. Try another title or omit local: to search
            online.
          </p>
        {/if}
      {/if}
    {/if}
  </div>
{/each}
<div class="composer">
  {#if feedback}<aside role="status">{feedback}</aside>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
  {#if playing}
    <div class="row">
      <b>{playing.title}</b><button onclick={stop}>Close player</button>
    </div>
    {#key playing.src}
      {#if playing.kind === "youtube"}
        {#if playing.detail}<aside>{playing.detail}</aside>{/if}
        <iframe
          title={playing.title}
          src={playing.src}
          referrerpolicy="strict-origin"
          allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
          allowfullscreen
        ></iframe>
      {:else if playing.kind === "music"}<audio
          src={playing.src}
          controls
          {@attach playNow}
          onerror={() =>
            (error = "Cannot play this file. Check its format and location.")}
        ></audio>
      {:else}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          src={playing.src}
          controls
          {@attach playNow}
          playsinline
          onerror={() =>
            (error = "Cannot play this file. Check its format and location.")}
        ></video>
      {/if}
    {/key}
  {/if}
  <form
    onsubmit={(event) => {
      event.preventDefault();
      send();
    }}
  >
    <input
      aria-label="Search library"
      bind:this={editor}
      placeholder={turns.length
        ? "Ask a follow-up or start another search"
        : "Ask a question, search, or control playback"}
      maxlength="160"
      bind:value={q}
    />
    <button class="submit" disabled={!q.trim()}>Send ↑</button>
  </form>
  <div class="options">
    <small>
      {status.model
        ? "Local model · Qwen3 0.6B"
        : preview
          ? "Browser preview · No LLM"
          : "Qwen3 0.6B unavailable · Keywords"}
    </small>
    <small>Titles search online · Use local: for private searches</small>
  </div>
</div>

<style>
  .drop {
    position: fixed;
    inset: 10px;
    display: grid;
    place-items: center;
    pointer-events: none;
    z-index: 10;
    background: #e6f4edf5;
    border: 2px dashed #08765a;
    border-radius: 20px;
    font-size: 24px;
  }
  .reply {
    white-space: pre-wrap;
    line-height: 1.55;
  }
  .title-result {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .title-result span {
    flex: none;
    color: #596761;
    font-size: 13px;
  }
  .track-result {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 44px;
    align-items: center;
    gap: 12px;
  }
  .track-result button {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border-radius: 50%;
    transition: background 0.15s;
  }
  .track-result .track-play {
    background: #14674f;
    color: #fff;
  }
  .track-result .track-play:hover:enabled {
    background: #094932;
  }
  .track-result .track-download {
    background: #e2eee7;
    color: #125a44;
  }
  .track-result .track-download:hover:enabled {
    background: #c9e6d7;
  }
  .track-result button:disabled {
    background: #e6ebe7;
    color: #687a72;
    opacity: 1;
    cursor: default;
  }
  .track-result button:focus-visible {
    outline: 3px solid #679885;
    outline-offset: 3px;
  }
  .track-result svg {
    width: 22px;
    height: 22px;
    stroke-width: 2;
  }
  .track {
    margin-left: auto;
  }

  .actions,
  .row,
  .suggestions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .row {
    justify-content: space-between;
    margin-bottom: 12px;
  }
  .actions:not(:empty) {
    margin-top: 12px;
  }
  .row button,
  .more,
  .catalogs {
    margin: 24px 0;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(345px, 100%), 1fr));
    gap: 22px;
  }
  .catalog {
    min-width: 0;
  }
  .hit {
    border-top: 1px solid #dde1d9;
    padding: 14px 0;
  }
  .turn {
    padding: 24px 0;
    overflow-wrap: anywhere;
    scroll-margin-top: 12px;
  }
  .question {
    background: #d6eae1;
    border-radius: 20px 20px 3px 20px;
    padding: 12px 18px;
    margin: 0 0 20px auto;
    width: fit-content;
    max-width: 85%;
  }
  iframe {
    display: block;
    width: 100%;
    height: clamp(200px, 36vh, 460px);
    border: 0;
    background: #111;
  }
  .title-result .track-play {
    display: grid;
    place-items: center;
    flex: none;
    border-radius: 50%;
    width: 44px;
    height: 44px;
    padding: 0;
    background: #c51b24;
    color: white;
  }
  .composer {
    overflow-wrap: anywhere;
    margin-top: auto;
    position: sticky;
    bottom: 0;
    padding: 13px 0 20px;
    background: #f8f8f3;
    border-top: 1px solid #dcded7;
  }
  .composer aside {
    font-size: 12px;
    margin-top: 8px;
  }
  .options {
    flex-wrap: wrap;
    gap: 8px;
  }
  summary {
    cursor: pointer;
  }
  .action {
    background: #e2eee7;
    color: #125a44;
    padding: 8px 13px;
    border-radius: 20px;
    font-size: 14px;
    font-weight: 600;
  }
  article button {
    margin-left: auto;
  }
  audio,
  video {
    width: 100%;
    max-height: 30vh;
  }
  details {
    margin-bottom: 26px;
  }
  :global(*) {
    box-sizing: border-box;
  }
  :global(body) {
    margin: 0;
    background: #f8f8f3;
    color: #202e2a;
    font:
      16px system-ui,
      sans-serif;
  }
  :global(main) {
    max-width: 900px;
    margin: auto;
    padding: 0 5%;
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    box-sizing: content-box;
  }
  header,
  .options,
  article,
  form,
  strong {
    display: flex;
    align-items: center;
  }
  header,
  .options {
    justify-content: space-between;
  }
  header {
    height: 78px;
    border-bottom: 1px solid #dcded7;
  }
  strong {
    font-size: 20px;
    letter-spacing: -0.8px;
    gap: 10px;
  }
  .accent {
    color: #08765a;
  }
  .mark {
    font-size: 32px;
    color: #08765a;
  }
  small,
  .label {
    color: #08634b;
    font-weight: 600;
  }
  section {
    padding: 60px 0 40px;
  }
  .label {
    text-transform: uppercase;
    font-size: 12px;
    letter-spacing: 1.6px;
  }
  h1 {
    font:
      normal clamp(32px, 5.6vw, 58px)/1.07 Georgia,
      serif;
    letter-spacing: -0.045em;
    margin: 14px 0 28px;
  }
  form {
    padding: 7px;
    background: white;
    border-radius: 15px;
    border: 1px solid #c8d2c9;
    box-shadow: 0 5px 16px #18352d08;
  }
  form:focus-within {
    outline: 2px solid #297b66;
  }
  form input {
    flex: 1;
    min-width: 0;
    font: inherit;
    border: 0;
    outline: none;
    padding: 0 12px;
  }
  button {
    color: inherit;
    background: none;
    border: none;
    cursor: pointer;
    font: inherit;
    padding: 0;
  }
  button:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .submit {
    color: white;
    background: #12634e;
  }
  .submit {
    padding: 14px 20px;
    border-radius: 10px;
    font-weight: 600;
  }
  .options,
  .summary,
  aside,
  article span,
  .composer small {
    font-size: 14px;
    color: #596761;
  }
  .options {
    margin-top: 14px;
  }
  input {
    accent-color: #12634e;
  }
  button:hover:not(:disabled) {
    text-decoration: underline;
  }
  .summary {
    padding: 24px 0 14px;
    overflow-wrap: anywhere;
  }
  article {
    border-top: 1px solid #dde1d9;
    gap: 16px;
    padding: 15px 0;
    overflow-wrap: anywhere;
  }
  article span {
    margin-left: auto;
  }
  aside {
    margin-top: 4px;
  }
  .icon {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
  }
  svg {
    width: 24px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .book {
    background: #d6eae1;
    color: #246548;
  }
  .movie {
    background: #f8e4ce;
    color: #98591f;
  }
  .music {
    background: #e6e1f7;
    color: #665396;
  }
  .series {
    background: #dce7f3;
    color: #395e8b;
  }

  @media (max-width: 550px) {
    section {
      padding: 38px 0 26px;
    }
    .submit {
      padding: 12px;
      font-size: 14px;
    }
    .options {
      font-size: 12px;
    }
  }
</style>

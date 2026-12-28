<script>
  import { onMount, tick } from "svelte";
  import { providers, intent, lookup, link, followUp } from "./catalogs.js";
  let online = $state(false),
    status = $state({}),
    q = $state(""),
    kind = $state("any"),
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
  function stop() {
    if (playing?.src.startsWith("blob:")) URL.revokeObjectURL(playing.src);
    playing = null;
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
    node.play().catch(() => {
      /* Controls stay available if autoplay is blocked. */
    });
  }
  function chooseFiles(event) {
    stop();
    picked = Array.from(event.currentTarget.files)
      .filter((f) => /^(audio|video)\//.test(f.type))
      .map((file) => ({
        file,
        title: file.name,
        kind: file.type.startsWith("audio") ? "music" : "movie",
        detail: "On this device",
      }));
    event.currentTarget.value = "";
  }
  function reset() {
    cancel();
    stop();
    turns = [];
    q = "";
    kind = "any";
    error = "";
    editor?.focus();
  }
  async function send(text = q) {
    const message = text.trim();
    if (!message) return;
    const prev = turns[turns.length - 1];
    const plan = followUp(message, prev?.plan, kind);
    const scope = plan.kinds.length === 1 ? plan.kinds[0] : "any";
    const groups = online
      ? plan.kinds.map((k) => ({
          ...providers[k],
          kind: k,
          items: [],
          busy: true,
          failed: false,
          expanded: false,
        }))
      : [];
    const files = picked.filter(
      (item) =>
        plan.kinds.includes(item.kind) &&
        plan.term
          .toLowerCase()
          .split(/\s+/)
          .every((word) => item.title.toLowerCase().includes(word)),
    );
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
    kind = "any";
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
      (/^(play|listen to|put on)\s/i.test(message) ||
        normalized === message.toLowerCase());
    const direct =
      wantsMusic && [...files, ...(initial?.items || [])].find(matchesLocal);
    if (direct) play(direct);
    for (const group of turn.groups) fetchGroup(group, plan.term);
    tick().then(() => {
      document.getElementById("turn" + id)?.scrollIntoView({ block: "start" });
      editor?.focus({ preventScroll: true });
    });
    try {
      turn.local = await post("/search", {
        q: plan.refined ? plan.term : message,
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
    });
    if (!response.ok) throw Error();
    return response.json();
  }
  onMount(() => {
    (async () => {
      try {
        status = await post("/status", {});
        online = !!status.demo;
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

<header>
  <strong>
    <span class="mark" aria-hidden="true">◩</span><span>
      a<span class="accent">LLM</span>edia
    </span>
  </strong><small>
    ● &nbsp; {online ? "Library + online" : "Local only"}
  </small>
  <button class="more" onclick={reset}>New chat</button>
</header>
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
    {#if item.file || item.media}
      <button class="action" onclick={() => play(item)}>
        {item.kind === "music" ? "Listen" : "Watch"}
      </button>
    {:else}<span>{names[item.kind]}</span>{/if}
  </article>
{/snippet}
{#if !turns.length}
  <section>
    <div class="label">{status.demo ? "Sample library" : "Your library"}</div>
    <h1>What are you looking for?</h1>
    <p>
      Ask for a title or artist. Then try “the book instead” or “the 1984
      version”.
    </p>
    <div class="suggestions">
      {#each ["Find the movie Dune", "Series Dark", "Read Frankenstein", "Play Aphex Twin"] as example}
        <button class="action" onclick={() => send(example)}>{example}</button>
      {/each}
    </div>
  </section>
  {#each picked as item}{@render localRow(item)}{/each}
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
              {#if group.kind === "music" && group.items.length}<aside>
                  Titles only. Select local music to listen here.
                </aside>{/if}
              {#each group.items.slice(0, turn.groups.length === 1 || group.expanded ? 10 : 3) as hit}
                <div class="hit">
                  <b>{hit.title}</b>
                  <aside>{hit.detail}</aside>
                  <div class="actions">
                    {#if hit.pg}
                      <button
                        class="action"
                        onclick={() => openResult({ read: hit.pg })}
                      >
                        Read ↗
                      </button>
                      <button
                        class="action"
                        onclick={() => openResult({ epub: hit.pg })}
                      >
                        Download EPUB ↗
                      </button>
                    {/if}
                    {#if group.kind === "movie" || group.kind === "series"}
                      <button
                        class="action"
                        onclick={() =>
                          openResult({
                            watch: hit.title.replace(/ \(.*film.*\)$/i, ""),
                          })}
                      >
                        Where to watch ↗
                      </button>
                    {/if}
                    {#if hit.dest}<button
                        class="more"
                        onclick={() => openResult(hit.dest)}
                      >
                        Details ↗
                      </button>{/if}
                  </div>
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
            : "in this folder"}. Try another title or enable online search.
        </p>
      {/if}
    {/if}
  </div>
{/each}
<div class="composer">
  {#if error}<p role="alert">{error}</p>{/if}
  {#if playing}
    <div class="row">
      <b>{playing.title}</b><button onclick={stop}>Close player</button>
    </div>
    {#key playing.src}
      {#if playing.kind === "music"}<audio
          src={playing.src}
          controls
          use:playNow
          onerror={() =>
            (error = "Cannot play this file. Check its format and location.")}
        ></audio>
      {:else}
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          src={playing.src}
          controls
          use:playNow
          playsinline
          onerror={() =>
            (error = "Cannot play this file. Check its format and location.")}
        ></video>
      {/if}
    {/key}
  {/if}
  <nav>
    {#each Object.entries(kinds) as [key, label]}<button
        class={{ active: kind === key }}
        onclick={() => (kind = key)}
      >
        {label}
      </button>{/each}
  </nav>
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
        : "Enter an artist, song or title"}
      maxlength="160"
      bind:value={q}
    />
    <button class="submit" disabled={!q.trim()}>Send ↑</button>
  </form>
  <div class="options">
    <label>
      <input
        type="checkbox"
        bind:checked={online}
        onchange={(event) => {
          if (!event.currentTarget.checked) cancel();
        }}
      /> Search online
    </label>
    {#if status.native}<small>Library menu to add local files</small>
    {:else}<label class="picker">
        Choose media<input
          type="file"
          accept="audio/*,video/*"
          multiple
          onchange={chooseFiles}
        />
      </label>{/if}
    <small>
      {status.model
        ? "Local model · Qwen3 0.6B"
        : preview
          ? "Browser preview · No LLM"
          : "Qwen3 0.6B unavailable · Keywords"}
    </small>
  </div>
  {#if online}<aside>
      Submitted titles go to matching catalogs. All media may query Wikipedia,
      TVmaze, Open Library and Piped for YouTube.
    </aside>{/if}
</div>

<style>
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
  .picker {
    color: #08634b;
    font-weight: 600;
    font-size: 14px;
  }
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
  .picker,
  summary {
    cursor: pointer;
  }
  .picker input {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
  }
  .picker:focus-within {
    outline: 2px solid teal;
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
  nav {
    margin-bottom: 12px;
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
  nav,
  strong,
  label {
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
  .submit,
  .active {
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
  label {
    gap: 6px;
  }
  input {
    accent-color: #12634e;
  }
  nav {
    gap: 4px;
    flex-wrap: wrap;
  }
  nav button {
    padding: 8px 14px;
    border-radius: 32px;
    font-size: 14px;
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
    nav button {
      padding: 8px;
      font-size: 13px;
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

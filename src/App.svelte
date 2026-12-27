<script>
  import { onMount } from "svelte";
  let status = $state({}),
    q = $state(""),
    kind = $state("any"),
    ai = $state(false),
    busy = $state(false),
    result = $state(null),
    error = $state("");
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
      const words = data.q.trim().toLowerCase().split(/\s+/);
      const items = examples
        .trim()
        .split("\n")
        .map((line) => {
          const [kind, title, detail] = line.split("|");
          return { kind, title, detail };
        })
        .filter(
          (item) =>
            (data.kind === "any" || item.kind === data.kind) &&
            words.every((word) =>
              (item.title + " " + item.detail).toLowerCase().includes(word),
            ),
        );
      return { items, plan: { title: data.q, kind: data.kind }, used: false };
    }
    const response = await fetch(url, {
      method: "POST",
      headers: { "X-Media-Finder": token, "Content-Type": "application/json" },
      body: JSON.stringify(data),
    });
    if (!response.ok) throw Error();
    return response.json();
  }
  async function search() {
    busy = true;
    error = "";
    try {
      result = await post("/search", { q, kind, ai });
    } catch {
      result = null;
      error = "Search failed. Try a shorter query or check the local app.";
    } finally {
      busy = false;
    }
  }
  onMount(async () => {
    try {
      status = await post("/status", {});
      ai = status.model;
      await search();
    } catch {
      error =
        "Open the full private link printed by Media Finder in your terminal.";
    }
  });
</script>

<header>
  <strong><span class="mark">◩</span> Media Finder</strong><small>
    ● &nbsp; Local only
  </small>
</header>
<section>
  <div class="label">{status.demo ? "Sample library" : "Your library"}</div>
  <h1>What are you looking for?</h1>
  <form
    onsubmit={(event) => {
      event.preventDefault();
      search();
    }}
  >
    <input
      aria-label="Search library"
      placeholder={ai
        ? "Try “Find the movie Dune”"
        : "Search by title or filename"}
      maxlength="160"
      bind:value={q}
      disabled={busy}
    />
    <button class="submit" disabled={busy}>
      {busy ? "Searching…" : "Search ↗"}
    </button>
  </form>
  <div class="options">
    <label>
      <input
        type="checkbox"
        disabled={!status.model || busy}
        bind:checked={ai}
      />
      {preview
        ? "Offline preview · Keywords only"
        : status.model
          ? "Use Qwen3 0.6B"
          : "Keyword search · Model unavailable"}
    </label>
    <button
      disabled={busy}
      onclick={() => {
        kind = "any";
        q = "";
        search();
      }}
    >
      Clear search
    </button>
  </div>
</section>
<nav>
  {#each Object.entries(kinds) as [key, label]}<button
      disabled={busy}
      class={{ active: kind === key }}
      onclick={() => {
        kind = key;
        search();
      }}
    >
      {label}
    </button>{/each}
</nav>
{#if error}<p role="alert">{error}</p>{/if}
{#if result}
  <div aria-live="polite" class="summary">
    {result.items.length === 100 ? "First 100" : result.items.length}
    {result.items.length === 1 ? "match" : "matches"}
    {#if result.plan.title}
      · {result.used ? "Qwen" : "Keyword"} · {kinds[result.plan.kind]} · “{result
        .plan.title}”{/if}
  </div>
  {#each result.items as item}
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
      <span>{names[item.kind]}</span>
    </article>
  {:else}
    <p>No matches. Try fewer words or choose All media.</p>
  {/each}
{/if}
<footer>
  {status.demo
    ? "Sample metadata only. Start with a library folder to search your files."
    : "Read-only filename index. File contents stay untouched."}
</footer>

<style>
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
    padding: 0 5% 48px;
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
  footer {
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
  footer {
    padding-top: 30px;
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

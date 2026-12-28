<script>
  import { onMount, tick } from "svelte";
  let { book, close, save } = $props();
  let dialog,
    page,
    index = $state(0),
    fraction = $state(0),
    font = $state(20),
    theme = $state("Paper"),
    timer,
    ready = false,
    warning = $state(false);
  function remember() {
    if (!ready) return;
    clearTimeout(timer);
    save({ index, fraction, font, theme }).catch(() => (warning = true));
  }
  async function go(i, ratio = 0) {
    ready = false;
    clearTimeout(timer);
    index = Math.max(0, Math.min(book.chapters.length - 1, i));
    await tick();
    page.scrollTop = ratio * Math.max(0, page.scrollHeight - page.clientHeight);
    fraction = ratio;
    ready = true;
    remember();
  }
  function scroll() {
    if (!ready) return;
    fraction = Math.min(
      1,
      Math.max(
        0,
        page.scrollTop / Math.max(1, page.scrollHeight - page.clientHeight),
      ),
    );
    clearTimeout(timer);
    timer = setTimeout(remember, 350);
  }
  function resize(delta) {
    font = Math.max(16, Math.min(30, font + delta));
    go(index, fraction);
  }
  onMount(() => {
    const pos = book.position || {};
    font = pos.font || 20;
    theme = pos.theme || "Paper";
    if (dialog.showModal) dialog.showModal();
    else dialog.setAttribute("open", "");
    go(pos.index || 0, pos.fraction || 0);
    window.addEventListener("pagehide", remember);
    return () => {
      window.removeEventListener("pagehide", remember);
      remember();
    };
  });
</script>

<dialog
  bind:this={dialog}
  onclose={close}
  aria-label="EPUB reader"
  class={{ night: theme === "Night", sepia: theme === "Sepia" }}
>
  <header>
    <button onclick={() => (dialog.close ? dialog.close() : close())}>
      ← Back
    </button><strong>
      {book.title}
    </strong>
    <button aria-label="Smaller text" onclick={() => resize(-2)}>A−</button>
    <button aria-label="Larger text" onclick={() => resize(2)}>A+</button>
    <select
      aria-label="Reading theme"
      bind:value={theme}
      onchange={() => tick().then(remember)}
    >
      <option>Paper</option><option>Sepia</option><option>Night</option>
    </select>
  </header>
  <progress
    aria-label="Reading progress"
    value={index + fraction}
    max={book.chapters.length}
  ></progress>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users can scroll the chapter) -->
  <section
    bind:this={page}
    onscroll={scroll}
    tabindex="0"
    aria-label="Book text"
  >
    <article style:font-size={font + "px"}>
      {#each book.chapters[index].blocks as block}
        {#if block.heading}<h2>{block.text}</h2>{:else}<p>{block.text}</p>{/if}
      {/each}
    </article>
  </section>
  <footer>
    <button disabled={index === 0} onclick={() => go(index - 1)}>← Prev</button>
    <select
      aria-label="Chapter"
      value={index}
      onchange={(e) => go(Number(e.currentTarget.value))}
    >
      {#each book.chapters as chapter, i}<option value={i}>
          {i + 1}. {chapter.label}
        </option>{/each}
    </select>
    <small>
      {warning ? "Unsaved" : index + 1 + " / " + book.chapters.length}
    </small>
    <button
      disabled={index + 1 === book.chapters.length}
      onclick={() => go(index + 1)}
    >
      Next →
    </button>
  </footer>
</dialog>

<style>
  dialog {
    background: #fcfcf9;
    color: #242c29;
    border: none;
    padding: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    overflow: hidden;
  }
  dialog[open] {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    grid-template-rows: auto 3px minmax(0, 1fr) auto;
  }
  .sepia {
    background: #f6ecd7;
    color: #412e20;
  }
  .night {
    background: #192321;
    color: #e3e7e2;
    color-scheme: dark;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px clamp(4px, 3vw, 40px);
    font: 14px system-ui;
  }
  footer {
    border-top: 1px solid #838e8244;
    justify-content: center;
  }
  strong,
  select {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  strong {
    flex: 1;
  }
  button,
  select {
    font: inherit;
    color: inherit;
    background: inherit;
    cursor: pointer;
    border: none;
    padding: 9px 6px;
    border-radius: 6px;
    white-space: nowrap;
  }
  button:hover,
  select {
    background: #7a99841a;
  }
  button:disabled {
    opacity: 0.35;
  }
  footer select {
    flex: 1;
    max-width: 480px;
  }
  section {
    overflow: auto;
    overscroll-behavior: contain;
  }
  article {
    max-width: 34em;
    margin: auto;
    padding: 2em 5% 5em;
    font:
      20px/1.7 Georgia,
      serif;
    overflow-wrap: anywhere;
    box-sizing: content-box;
  }
  p {
    white-space: pre-line;
    margin: 0 0 0.85em;
  }
  h2 {
    font-size: 1.55em;
    line-height: 1.3;
  }
  progress {
    width: 100%;
    height: 3px;
    accent-color: #478d71;
  }
</style>

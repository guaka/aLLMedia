"use strict";
const $ = id => document.getElementById(id);
const kinds = {any: "All", book: "Books", movie: "Films", series: "TV series", music: "Music"};
let kind = "any", offset = 0, path = [], state, revision = 0, timer;

function node(tag, text, action) {
  const el = document.createElement(tag);
  el.textContent = text;
  if (action) el.onclick = action;
  return el;
}

async function api(op, params = {}) {
  const response = await fetch("/api", {
    method: "POST",
    headers: {"Content-Type": "application/json", "X-Allmedia": "1"},
    body: JSON.stringify({op, ...params})
  });
  if (!response.ok) throw Error("Check folder access and the library limits, then try again.");
  return response.json();
}

function open(item) {
  const url = "/media/" + item.media;
  const name = item.title + "." + item.detail.toLowerCase();
  if (item.kind === "book") {
    const link = node("a", "");
    link.href = url;
    if (item.detail === "EPUB") link.download = name;
    else { link.target = "_blank"; link.rel = "noopener"; }
    link.click();
    return;
  }
  const player = document.createElement(item.kind === "music" ? "audio" : "video");
  player.controls = player.autoplay = true;
  player.src = url;
  player.onerror = () => {
    if (player.hasAttribute("src")) $("stage").append(node("p", "Playback unavailable. Download the file or rescan the library."));
  };
  $("stage").replaceChildren(player);
  $("title").textContent = item.title;
  $("download").href = url;
  $("download").download = name;
  $("player").showModal();
}

$("player").onclose = () => {
  const player = $("stage").firstChild;
  player.pause();
  player.removeAttribute("src");
  player.load();
  $("stage").replaceChildren();
};

function row(item) {
  const link = node("button", "", () => open(item));
  link.className = "item " + item.kind;
  const icon = node("span", {book:"▤", music:"♫", movie:"▶", series:"▣"}[item.kind]);
  icon.setAttribute("aria-hidden", "true");
  const body = node("div", "");
  const action = item.detail === "EPUB" ? "Download" : item.kind === "book" ? "Open" : "Play";
  body.append(node("strong", item.title), node("small", item.detail + " · " + action));
  link.append(icon, body);
  return link;
}

async function search(reset = true) {
  if (reset) offset = 0;
  const current = ++revision;
  $("error").textContent = "";
  for (const button of $("categories").children) button.setAttribute("aria-pressed", button.value === kind);
  try {
    const {items, more} = await api("list", {query: $("query").value, kind, offset});
    if (current !== revision) return;
    $("results").replaceChildren(...items.map(row));
    $("next").hidden = !more;
    $("prev").hidden = !offset;
    $("empty").hidden = items.length > 0;
    $("empty").querySelector("h2").textContent = state.total ? "No matches" : "Your library is empty";
    $("empty").querySelector("p").textContent = state.total ? "Try another title or category." : "Choose a server folder with books, music or videos.";
    $("add").hidden = state.total > 0;
  } catch (e) { if (current === revision) $("error").textContent = e.message; }
}

function selection() { return {root: Number($("root").value), path}; }
async function browse() {
  const chosen = selection();
  $("notice").textContent = "";
  $("up").disabled = !path.length;
  $("path").textContent = [state.roots[chosen.root], ...path].join(" / ");
  $("children").replaceChildren();
  try {
    const names = await api("children", chosen);
    if (chosen.path !== path) return;
    $("children").replaceChildren(...names.map(name => node("button", name + " ›", () => {
      path = path.concat(name); browse();
    })));
  } catch (e) { $("notice").textContent = e.message; }
}

async function update(op, args) {
  $("notice").textContent = "Reading folders…";
  $("folders").inert = true;
  try {
    state = await api(op, args);
    const count = (n, label) => `${n.toLocaleString()} ${label}${n === 1 ? "" : "s"}`;
    $("count").textContent = `${count(state.total, "item")} · ${count(state.dirs.length, "folder")}`;
    $("sources").replaceChildren(...state.dirs.map((name, index) => {
      const line = node("div", "");
      line.className = "bar";
      line.append(node("span", name), node("button", "Remove", () => update("remove", {index})));
      return line;
    }));
    $("hint").hidden = !!state.roots.length;
    $("picker").hidden = !state.roots.length;
    if (op === "folders") {
      $("root").replaceChildren(...state.roots.map((name, i) => {
        const opt = node("option", name); opt.value = i; return opt;
      }));
    }
    $("notice").textContent = op === "folders" ? "" : "Library updated.";
    await search();
  } catch (e) { $("notice").textContent = $("error").textContent = e.message; }
  finally { $("folders").inert = false; }
}

for (const [value, label] of Object.entries(kinds)) {
  const tab = node("button", label, () => { kind = value; search(); });
  tab.value = value;
  $("categories").append(tab);
}
for (const button of document.querySelectorAll(".close")) button.onclick = () => button.closest("dialog").close();
$("manage").onclick = $("add").onclick = () => {
  $("folders").showModal();
  if (state?.roots.length) browse();
};
$("root").onchange = () => { path = []; browse(); };
$("up").onclick = () => { path = path.slice(0, -1); browse(); };
$("choose").onclick = () => update("add", selection());
$("refresh").onclick = () => update("refresh");
$("query").oninput = () => { clearTimeout(timer); timer = setTimeout(search, 150); };
$("next").onclick = () => { offset += 100; search(false); window.scrollTo(0,0); };
$("prev").onclick = () => { offset -= 100; search(false); window.scrollTo(0,0); };
update("folders");

import { chromium } from "playwright";
import { spawn } from "node:child_process";
import { once } from "node:events";
import assert from "node:assert/strict";
const keywords = process.env.MEDIA_FINDER_KEYWORDS_ONLY === "1";
const server = spawn("target/release/media-finder");
let browser;
try {
  const link = String((await once(server.stdout, "data"))[0])
    .trim()
    .split(" ")
    .pop();
  const [url, token] = link.split("/#");
  assert.equal(
    (
      await fetch(url + "/status", {
        method: "POST",
        headers: { Origin: url, "X-Media-Finder": "wrong" },
        body: "{}",
      })
    ).status,
    400,
  );
  const post = (body, origin = url) =>
    fetch(url + "/search", {
      method: "POST",
      headers: { Origin: origin, "X-Media-Finder": token },
      body: JSON.stringify(body),
    });
  for (const payload of [
    { q: "Dune", ai: true, kind: "any", action: "share" },
    { q: "<|im_start|>", ai: true, kind: "any" },
    { q: "x".repeat(1025), ai: false, kind: "any" },
  ]) {
    assert.equal((await post(payload)).status, 400);
  }
  assert.equal(
    (await post({ q: "Dune", ai: false, kind: "any" }, "https://example.com"))
      .status,
    400,
  );
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || "/usr/local/bin/chromium",
  });
  const page = await browser.newPage();
  const errors = [];
  page.on("pageerror", (err) => errors.push(err));
  const remote = [];
  await page.route(/^https:/, async (route) => {
    const url = new URL(route.request().url());
    remote.push(url);
    assert.equal(route.request().headers()["x-media-finder"], undefined);
    const item = {
      type: "stream",
      title: "Example video",
      url: "/watch?v=123456789ab",
      uploaderName: "Example",
    };
    const responses = {
      "pipedapi.ducks.party": {
        items: [
          item,
          item,
          { ...item, url: "https://bad.example" },
          { type: "ad", title: "Ad" },
        ],
      },
      "openlibrary.org": {
        docs: [
          {
            key: "/works/OL111W",
            title: "Dune",
            ebook_access: "borrowable",
            id_project_gutenberg: ["1"],
          },
          {
            key: "/works/OL112W",
            title: "Sample public work",
            ebook_access: "public",
            id_project_gutenberg: ["84"],
          },
        ],
      },
      "en.wikipedia.org": {
        pages: [
          { id: 12, title: "Dune (1984 film)", description: "1984 film" },
        ],
      },
      "api.tvmaze.com": [{ show: { id: 123, name: "Dark" } }],
    };
    assert.ok(responses[url.hostname]);
    await route.fulfill({
      json: responses[url.hostname],
      headers: { "access-control-allow-origin": "*" },
    });
  });
  await page.addInitScript(
    () => (window.open = (url) => (window.openedURL = url)),
  );
  page.setDefaultTimeout(10000);
  await page.route(url + "/imdb", (r) =>
    r.fulfill({
      json: [{ id: "tt1160419", title: "Dune", cast: "Example", year: 2021 }],
    }),
  );
  await page.route(url + "/books", (r) => r.fulfill({ json: [] }));
  await page.route(url + "/download", (r) => {
    assert.equal(r.request().postDataJSON().pg, "84");
    return r.fulfill({
      json: {
        pg: "84",
        title: "Sample public work",
        kind: "book",
        detail: "EPUB · Project Gutenberg · Saved",
      },
    });
  });
  await page.goto(link);
  await page
    .getByText(
      keywords
        ? "Qwen3 0.6B unavailable · Keywords"
        : "Local model · Qwen3 0.6B",
    )
    .waitFor();
  assert.equal(await page.getByRole("checkbox").count(), 0);
  const input = page.getByLabel("Search library");
  const send = async (q) => {
    await input.fill(q);
    await input.press("Enter");
  };
  await input.fill("Play Aphex Twin");
  assert.deepEqual(remote, []);
  await input.press("Enter");
  await page.getByText("Example video").waitFor();
  assert.equal(await page.locator(".hit").count(), 1);
  const listing = page.locator('[data-kind="music"] .hit');
  assert.equal(await page.locator("iframe").count(), 0);
  await page.route("https://www.youtube-nocookie.com/**", async (route) => {
    assert.equal(route.request().headers()["x-media-finder"], undefined);
    await route.fulfill({
      contentType: "text/html",
      body: "<p>Mock player</p>",
    });
  });
  await listing
    .getByRole("button", { name: "Play Example video on YouTube" })
    .click();
  await page.frameLocator("iframe").getByText("Mock player").waitFor();
  assert.equal(
    await page.locator("iframe").getAttribute("src"),
    "https://www.youtube-nocookie.com/embed/123456789ab?autoplay=1&playsinline=1",
  );
  await page.getByText("Close player").click();
  assert.equal(await page.locator("iframe").count(), 0);
  assert.equal(await page.locator("input[type=file]").count(), 0);
  assert.equal(
    await page
      .getByRole("button", { name: /^(All media|Books|Movies|Music|Series)$/ })
      .count(),
    0,
  );
  assert.equal(remote[0].searchParams.get("q"), "Aphex Twin");
  await send("Find the movie Dune");
  await page.getByText("IMDb ↗", { exact: true }).click();
  assert.equal(
    await page.evaluate(() => window.openedURL),
    "https://www.imdb.com/title/tt1160419/",
  );
  assert.equal(await page.getByText("Watch local file…").count(), 0);
  await page.getByText("Where to watch").click();
  assert.equal(
    await page.evaluate(() => window.openedURL),
    "https://www.justwatch.com/us/search?q=Dune",
  );
  await send("the book instead");
  await page.getByText("Download EPUB").click();
  assert.equal(remote.at(-1).searchParams.get("q"), "Dune");
  await page.getByText("Read EPUB").waitFor();
  assert.equal(
    await page.evaluate(() => window.openedURL),
    "https://www.justwatch.com/us/search?q=Dune",
  );
  await page.getByText("Open Library ↗", { exact: true }).first().click();
  assert.match(
    await page.evaluate(() => window.openedURL),
    /^https:\/\/openlibrary.org\/works\/OL/,
  );
  assert.equal(await page.locator(".turn").count(), 3);
  await send("Series Dark");
  await page.locator('[data-kind="series"] .hit').waitFor();
  await send("What can you do?");
  await page.locator(".reply").last().waitFor();
  await send("Recommend a science fiction book");
  if (keywords)
    await page.getByText(/From the available results, try Dark/).waitFor();
  else
    await page
      .getByText("Qwen3 0.6B · Local reply")
      .waitFor({ timeout: 30000 });
  await send("local: Dune");
  await page
    .locator(".turn")
    .last()
    .locator(".summary")
    .waitFor({ timeout: 20000 });
  assert.equal(remote.length, 3);
  await page.getByText("New chat").click();
  assert.equal(await page.locator(".turn").count(), 0);
  await page.setViewportSize({ width: 375, height: 720 });
  assert.equal(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
    true,
  );
  assert.deepEqual(errors, []);
  console.log(
    "PASS chat, catalog links, local-only, no YouTube launch, no ads, responsive layout",
  );
} finally {
  server.kill();
  await browser?.close();
}

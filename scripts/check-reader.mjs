import { chromium } from "playwright";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, mkdir, writeFile, rm, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { zipSync, strToU8 } from "fflate";
import assert from "node:assert/strict";
const home = await mkdtemp(join(tmpdir(), "reader-"));
const dir = join(
  home,
  process.platform === "darwin"
    ? "Library/Application Support"
    : ".local/share",
  "aLLMedia/Books/84",
);
const epub = process.argv[2]
  ? await readFile(process.argv[2])
  : zipSync({
      mimetype: [strToU8("application/epub+zip"), { level: 0 }],
      "META-INF/container.xml": strToU8(
        '<container><rootfile full-path="Book/content.opf"/></container>',
      ),
      "Book/content.opf": strToU8(
        '<package><manifest><item id="a" href="a.xhtml"/><item id="b" href="b.xhtml"/></manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>',
      ),
      "Book/a.xhtml": strToU8(
        '<html><body><h1>Introduction</h1><div>Before <span>the paragraph.</span><p>Hello!</p>After <em>it</em>.</div><div>Line one<br/>Line two</div><span>Outside.</span><script>window.injected=true</script><img src="https://invalid.example/test"/></body></html>',
      ),
      "Book/b.xhtml": strToU8(
        "<html><body><h1>Chapter Two</h1>" +
          "<p>Some text.</p>".repeat(200) +
          "</body></html>",
      ),
    });
let browser, server;
try {
  await mkdir(dir, { recursive: true });
  await writeFile(join(dir, "book.epub"), epub);
  await writeFile(join(dir, "title"), "Reader test");
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || "/usr/local/bin/chromium",
  });
  const page = await browser.newPage({ viewport: { width: 390, height: 700 } });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", (err) => errors.push(err));
  page.on("request", (r) => {
    if (r.url().startsWith("https:")) errors.push(r.url());
  });
  const launch = async () => {
    server = spawn("target/release/media-finder", [], {
      env: { ...process.env, HOME: home, MEDIA_FINDER_KEYWORDS_ONLY: "1" },
    });
    const link = String((await once(server.stdout, "data"))[0])
      .trim()
      .split(" ")
      .pop();
    await page.goto(link);
    await page.getByText("Read EPUB", { exact: true }).first().click();
    await page.getByRole("dialog").waitFor();
  };
  await launch();
  assert.equal(await page.locator("dialog script,dialog img").count(), 0);
  if (!process.argv[2]) {
    assert.deepEqual(
      await page.locator("dialog article > *").allTextContents(),
      [
        "Introduction",
        "Before the paragraph.",
        "Hello!",
        "After it.",
        "Line one\nLine two",
        "Outside.",
      ],
    );
  }
  await page.getByText("Next →").click();
  await page.getByLabel("Reading theme").selectOption("Night");
  const saved = page.waitForResponse(
    (r) =>
      r.url().endsWith("/position") &&
      r.request().postDataJSON().position?.font === 22 &&
      (Boolean(process.argv[2]) ||
        r.request().postDataJSON().position.fraction > 0),
  );
  await page.getByLabel("Larger text").click();
  await page.locator("dialog section").evaluate((n) => (n.scrollTop = 180));
  await saved;
  await page.getByText("← Back").click();
  await page.getByRole("dialog").waitFor({ state: "hidden" });
  server.kill();
  await launch();
  assert.equal(
    await page.getByLabel("Chapter", { exact: true }).inputValue(),
    "1",
  );
  assert.equal(await page.getByLabel("Reading theme").inputValue(), "Night");
  assert.equal(
    await page
      .locator("dialog article")
      .evaluate((n) => getComputedStyle(n).fontSize),
    "22px",
  );
  if (!process.argv[2])
    assert.ok(
      (await page.locator("dialog section").evaluate((n) => n.scrollTop)) > 150,
    );
  assert.deepEqual(errors, []);
  console.log(
    "PASS local EPUB, chapter navigation, reader preferences and restart",
    await page.locator("footer option").count(),
  );
} finally {
  server?.kill();
  await browser?.close();
  await rm(home, { recursive: true, force: true });
}

import { chromium } from "playwright";
import { spawn } from "node:child_process";
import { once } from "node:events";
import assert from "node:assert/strict";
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
  page.on("request", (req) => assert.equal(new URL(req.url()).origin, url));
  await page.goto(link);
  await page.waitForSelector("article");
  assert.equal(await page.locator("article").count(), 8);
  await page.getByLabel("Search library").fill("Find the movie Dune");
  await page.locator("button.submit").click();
  await page
    .getByText("1 match · Qwen · Movies · “Dune”")
    .waitFor({ timeout: 10000 });
  assert.equal(await page.locator("article").count(), 1);
  assert.match(await page.locator("article").innerText(), /1984/);
  await page.setViewportSize({ width: 375, height: 720 });
  await page.getByText("Clear search").click();
  await page.getByLabel("Use Qwen3 0.6B").uncheck();
  await page.getByLabel("Search library").fill("Dune");
  await page.locator("button.submit").click();
  await page.getByText("2 matches · Keyword", { exact: false }).waitFor();
  assert.equal(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
    true,
  );
  assert.deepEqual(errors, []);
  console.log("PASS browser, model, fallback, mobile layout, denied requests");
} finally {
  server.kill();
  await browser?.close();
}

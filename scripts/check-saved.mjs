import { chromium } from "playwright";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
const home = await mkdtemp(join(tmpdir(), "media-saved-"));
let browser, server;
try {
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || "/usr/local/bin/chromium",
  });
  const page = await browser.newPage();
  page.setDefaultTimeout(7500);
  const errors = [];
  page.on("pageerror", (err) => errors.push(err));
  await page.route(/^https:/, async (route) => {
    const url = new URL(route.request().url());
    if (url.hostname !== "pipedapi.ducks.party" || url.pathname !== "/search") {
      errors.push(url.href);
      return route.abort();
    }
    await route.fulfill({
      json: {
        items: [
          {
            type: "stream",
            title: "Silence",
            url: "/watch?v=123456789ab",
            uploaderName: "Test artist",
          },
        ],
      },
      headers: { "access-control-allow-origin": "*" },
    });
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
    await page.getByText("New chat").waitFor();
  };
  await launch();
  await page.evaluate(async () => {
    const dt = new DataTransfer();
    const wav = new ArrayBuffer(160044);
    const view = new DataView(wav);
    function str(offset, s) {
      new Uint8Array(wav, offset, s.length).set(new TextEncoder().encode(s));
    }
    str(0, "RIFF");
    str(8, "WAVEfmt ");
    str(36, "data");
    for (const [offset, n] of [
      [4, 160036],
      [16, 16],
      [24, 8000],
      [28, 16000],
      [40, 160000],
    ])
      view.setUint32(offset, n, true);
    for (const [offset, n] of [
      [20, 1],
      [22, 1],
      [32, 2],
      [34, 16],
    ])
      view.setUint16(offset, n, true);
    dt.items.add(new File([wav], "Silence.wav", { type: "audio/wav" }));
    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d");
    const stream = canvas.captureStream(20);
    const recorder = new MediaRecorder(stream, {
      mimeType: "video/webm;codecs=vp8",
    });
    const clip = new Promise(
      (ok) => (recorder.ondataavailable = (e) => ok(e.data)),
    );
    recorder.start();
    for (let n = 0; n < 12; n++) {
      ctx.fillRect(n, 0, 1, 1);
      await new Promise((r) => setTimeout(r, 60));
    }
    recorder.stop();
    dt.items.add(
      new File([await clip], "Test clip.webm", { type: "video/webm" }),
    );
    window.dispatchEvent(
      new DragEvent("drop", { dataTransfer: dt, cancelable: true }),
    );
  });
  const row = (name) =>
    page.locator("article").filter({ hasText: name }).first();
  await row("Test clip.webm").getByText("Save to aLLMedia").click();
  await page.getByText("Test clip.webm saved to aLLMedia.").waitFor();
  const input = page.getByLabel("Search library");
  await input.fill("music Silence");
  await input.press("Enter");
  const track = page.locator(".track-result");
  await track.getByRole("button", { name: "Play Silence" }).click();
  await page.waitForFunction(
    () => document.querySelector("audio")?.currentTime > 0,
  );
  await page.getByText("Close player").click();
  await track
    .getByRole("button", { name: "Save to aLLMedia — Silence" })
    .click();
  await track.getByText("Saved in aLLMedia").waitFor();
  const download = page.waitForEvent("download");
  await track.getByRole("button", { name: "Save a copy of Silence" }).click();
  assert.equal((await download).suggestedFilename(), "Silence.wav");
  await page.getByText("New chat").click();
  await row("Silence.wav").getByText("▶ Play").click();
  await page.waitForFunction(
    () => document.querySelector("audio")?.currentTime > 0,
  );
  const stored = page.waitForResponse(
    (r) =>
      r.url().endsWith("/position") &&
      r.request().postDataJSON().position?.seconds >= 3,
  );
  await page.locator("audio").evaluate((a) => {
    a.currentTime = 3;
    a.pause();
  });
  assert.ok((await stored).ok());
  await page.getByText("Close player").click();
  server.kill();
  await launch();
  await row("Silence.wav").getByText("▶ Play").click();
  await page.waitForFunction(
    () => document.querySelector("audio")?.currentTime >= 3,
    undefined,
    { timeout: 2000 },
  );
  await row("Test clip.webm").getByText("Watch").click();
  await page.waitForFunction(
    () => document.querySelector("video")?.currentTime > 0,
  );
  assert.deepEqual(errors, []);
  console.log(
    "PASS saving local audio and video, playback after restart, resume position",
  );
} finally {
  server?.kill();
  await browser?.close();
  await rm(home, { recursive: true, force: true });
}

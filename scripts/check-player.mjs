import { chromium } from "playwright";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, writeFile, unlink, rmdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
const root = await mkdtemp(join(tmpdir(), "media-test-"));
const track = join(root, "Silence.wav");
const wav = Buffer.alloc(80044);
wav.write("RIFF");
wav.writeUInt32LE(wav.length - 8, 4);
wav.write("WAVEfmt ", 8);
wav.writeUInt32LE(16, 16);
wav.writeUInt16LE(1, 20);
wav.writeUInt16LE(1, 22);
wav.writeUInt32LE(8000, 24);
wav.writeUInt32LE(16000, 28);
wav.writeUInt16LE(2, 32);
wav.writeUInt16LE(16, 34);
wav.write("data", 36);
wav.writeUInt32LE(wav.length - 44, 40);
await writeFile(track, wav);
const server = spawn("target/release/media-finder", ["music=" + root], {
  env: { ...process.env, MEDIA_FINDER_KEYWORDS_ONLY: "1" },
});
let browser;
try {
  const link = String((await once(server.stdout, "data"))[0])
    .trim()
    .split(" ")
    .pop();
  browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || "/usr/local/bin/chromium",
  });
  const p = await browser.newPage();
  p.setDefaultTimeout(6000);
  p.on("request", (req) =>
    assert.equal(new URL(req.url()).origin, new URL(link).origin),
  );
  await p.goto(link);
  await p.getByText("▶ Play", { exact: true }).click();
  await p.waitForFunction(
    () => document.querySelector("audio")?.currentTime > 0,
  );
  const send = async (q) => {
    const input = p.getByLabel("Search library");
    await input.fill(q);
    await input.press("Enter");
  };
  await send("pause");
  await p.waitForFunction(() => document.querySelector("audio").paused);
  await send("resume");
  await p.waitForFunction(() => !document.querySelector("audio").paused);
  await p.evaluate(() => {
    const dt = new DataTransfer();
    dt.items.add(new File(["test"], "Test.mp3", { type: "audio/mpeg" }));
    window.dispatchEvent(
      new DragEvent("drop", { dataTransfer: dt, cancelable: true }),
    );
  });
  await p.getByText(/1 new files?/).waitFor();
  const src = await p.locator("audio").evaluate((a) => {
    a.currentTime = 3;
    return a.src;
  });
  const res = await fetch(src, { headers: { Range: "bytes=0-3" } });
  assert.equal(res.status, 206);
  assert.equal(await res.text(), "RIFF");
  assert.equal((await fetch(new URL("/media/bad", link))).status, 404);
  await p.getByText("Close player").click();
  await unlink(track);
  assert.equal((await fetch(src)).status, 404);
  console.log(
    "PASS local audio, partial reads, denied missing file, no remote access",
  );
} finally {
  server.kill();
  await browser?.close();
  await unlink(track).catch(() => {});
  await rmdir(root);
}

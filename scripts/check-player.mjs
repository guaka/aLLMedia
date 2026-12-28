import {
  launchBrowser,
  messageSender,
  silentWav,
  startServer,
} from "./check-utils.mjs";
import { mkdtemp, writeFile, unlink, rmdir } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
const root = await mkdtemp(join(tmpdir(), "media-test-"));
const track = join(root, "Silence.wav");
let browser, server;
try {
  await writeFile(track, silentWav(5));
  server = await startServer({ args: ["music=" + root] });
  const { link } = server;
  browser = await launchBrowser();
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
  const send = messageSender(p);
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
  server?.kill();
  await browser?.close();
  await unlink(track).catch(() => {});
  await rmdir(root);
}

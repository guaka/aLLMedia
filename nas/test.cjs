// Build with cargo build --release --manifest-path nas/Cargo.toml first.
const assert = require("node:assert/strict");
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const { once } = require("node:events");
const { chromium } = require("playwright");
const root = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "allmedia-"));
const binary = process.env.ALLMEDIA_BIN || path.join(__dirname, "target/release/allmedia");
const folder = path.join(root, "Archive");
const password = "test-only-private";
const env = { ...process.env, ALLMEDIA_PASSWORD:password };
const auth = "Basic " + Buffer.from("allmedia:" + password).toString("base64");

async function check() {
  fs.mkdirSync(folder);
  fs.symlinkSync(root, path.join(root,"outside"));
  fs.writeFileSync(path.join(folder, "Example.epub"), "PK\x03\x04test bytes");
  fs.writeFileSync(path.join(folder, "Finale.S01E02.mp4"), "0000ftypisom");
  fs.writeFileSync(path.join(folder, "Feature.mov"), "0000ftypisom");
  const song = path.join(folder, "Night_Sky.wav");
  const wave = Buffer.alloc(64044);
  wave.write("RIFF"); wave.writeUInt32LE(64036,4); wave.write("WAVEfmt ",8);
  wave.writeUInt32LE(16,16); wave.writeUInt16LE(1,20); wave.writeUInt16LE(1,22);
  wave.writeUInt32LE(8000,24); wave.writeUInt32LE(16000,28); wave.writeUInt16LE(2,32);
  wave.writeUInt16LE(16,34); wave.write("data",36); wave.writeUInt32LE(64000,40);
  fs.writeFileSync(song,wave);
  fs.chmodSync(folder,0o555);
  const rows = JSON.parse(execFileSync(binary,["search","--dir",folder,"--kind","series"]));
  assert.equal(rows.items.length,1);
  assert.throws(() => execFileSync(binary,["serve","--bind","0.0.0.0:0",folder],
    {env:{...env,ALLMEDIA_PASSWORD:""},stdio:"pipe",timeout:2000}),err => err.status === 1);
  const child = spawn(binary, ["serve","--bind","127.0.0.1:0","--browse",root],{env});
  let browser;
  try {
    const [line] = await once(child.stdout, "data");
    const url = line.toString().split(" ")[1];
    const api = (op, params) => fetch(url+"api", {
      method:"POST", headers:{Authorization:auth,"X-Allmedia":"1"},
      body:JSON.stringify({op,...params})
    });
    assert.equal((await fetch(url)).status,401);
    assert.equal((await fetch(url+"api",{method:"POST",headers:{Authorization:auth},body:"{}"})).status,403);
    for (const dir of ["..","outside","/tmp","Archive/..","."]) {
      assert.equal((await api("add",{root:0,path:[dir]})).status,400);
    }
    browser = await chromium.launch({args:["--no-sandbox"]});
    const page = await browser.newPage({httpCredentials:{username:"allmedia",password}});
    page.setDefaultTimeout(6000);
    page.on("pageerror", e => { throw e; });
    await page.goto(url);
    const click = name => page.getByRole("button",{name,exact:true}).click();
    await click("Add folder");
    await click("Archive ›");
    await click("Add this folder");
    await page.waitForSelector("#sources button");
    await click("Close");
    await page.waitForSelector(".item:nth-child(4)");
    if (process.env.SCREENSHOT) await page.screenshot({path:process.env.SCREENSHOT});
    await click("Music");
    await page.waitForFunction(() => document.querySelectorAll(".item").length === 1);
    await page.locator(".item").click();
    await page.waitForFunction(() => document.querySelector("audio")?.duration === 4);
    await click("Close");
    await click("All");
    await page.setViewportSize({width:375,height:720});
    await page.locator("#query").fill("example");
    await page.waitForFunction(() => document.querySelectorAll(".item").length === 1 && document.querySelector(".book"));
    assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth),true);
    const list = await (await api("list",{kind:"music",query:"sky",offset:0})).json();
    const media = url+"media/"+list.items[0].media;
    const partial = await fetch(media,{headers:{Authorization:auth, Range:"bytes=8-11"}});
    assert.equal(partial.status,206);
    assert.equal(await partial.text(),"WAVE");
    assert.equal((await fetch(media,{headers:{Authorization:auth,Range:"bytes=999999-"}})).status,416);
    await click("Folders");
    await click("Rescan library");
    await page.getByText("Library updated.").waitFor();
    assert.equal((await fetch(media,{headers:{Authorization:auth}})).status,404);
    const refreshed = await (await api("list",{kind:"music",query:"",offset:0})).json();
    assert.equal(refreshed.items.length,1);
    await click("Remove");
    await page.waitForFunction(() => !document.querySelector("#sources button"));
    assert.equal((await fetch(url+"media/"+refreshed.items[0].media,{headers:{Authorization:auth}})).status,404);
    assert.deepEqual(fs.readFileSync(song),wave);
    assert.equal(fs.readdirSync(folder).length,4);
    console.log("PASS CLI, auth, folder boundaries, Chromium, audio, range requests, read-only removal");
  } finally {
    child.kill();
    if (browser) await browser.close();
  }
}
check().finally(() => {
  fs.chmodSync(folder,0o755);
  fs.rmSync(root,{recursive:true});
});

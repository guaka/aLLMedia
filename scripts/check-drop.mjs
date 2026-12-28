import { collectDrop } from "../src/drop.js";
import assert from "node:assert/strict";
const file = (name) => ({
  name,
  isFile: true,
  file: (resolve) => resolve({ name, size: 100 }),
});
const folder = (name, ...batches) => ({
  name,
  isDirectory: true,
  createReader: () => ({
    readEntries(resolve) {
      resolve(batches.shift() || []);
    },
  }),
});
const root = folder(
  "Library",
  [folder("Artist", [file("Track.mp3")]), file("Film.mp4")],
  [
    file("Novel.epub"),
    file(".hidden.wav"),
    file("bad.exe"),
    folder("Season 1", [file("Pilot.mkv")]),
  ],
);
const { items } = await collectDrop({
  items: [{ webkitGetAsEntry: () => root }],
});
assert.deepEqual(
  items.map((i) => i.kind),
  ["music", "movie", "book", "series"],
);
assert.equal(items[0].title, "Library · Artist · Track.mp3");
console.log(
  "PASS nested folders, multiple batches, media types and hidden files",
);

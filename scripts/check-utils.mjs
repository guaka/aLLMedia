import { spawn } from "node:child_process";
import { once } from "node:events";
import { chromium } from "playwright";

export function launchBrowser() {
  return chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
}

export async function startServer({
  args = [],
  home,
  keywordsOnly = true,
} = {}) {
  const env = { ...process.env };
  if (home) env.HOME = home;
  if (keywordsOnly) env.MEDIA_FINDER_KEYWORDS_ONLY = "1";
  const server = spawn("target/release/media-finder", args, { env });
  try {
    await once(server, "spawn");
    const [data] = await once(server.stdout, "data", {
      signal: AbortSignal.timeout(15000),
    });
    const link = String(data).trim().split(" ").pop();
    return { link, kill: () => server.kill() };
  } catch (error) {
    server.kill();
    throw error;
  }
}

export function messageSender(page) {
  const input = page.getByLabel("Search library");
  return async (message) => {
    await input.fill(message);
    await input.press("Enter");
  };
}

export function silentWav(seconds) {
  const sampleRate = 8000;
  const bytesPerSecond = sampleRate * 2; // Mono, 16-bit PCM
  const wav = Buffer.alloc(44 + seconds * bytesPerSecond);
  wav.write("RIFF");
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write("WAVEfmt ", 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(sampleRate, 24);
  wav.writeUInt32LE(bytesPerSecond, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write("data", 36);
  wav.writeUInt32LE(wav.length - 44, 40);
  return wav;
}

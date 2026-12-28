"""Launch the native app twice in a temporary home, using real local media."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import wave


def build(work):
    driver = work / "driver.o"
    subprocess.run(["clang", "-fobjc-arc", "-fblocks", "-c", "tests/e2e.m", "-o", driver], check=True)
    build = subprocess.check_output([
        "cargo", "rustc", "--locked", "--profile", "e2e", "--bin", "media-finder",
        "--message-format=json-render-diagnostics", "--", "-C", f"link-arg={driver}",
    ], text=True, env=dict(os.environ, CFLAGS="-DALLMEDIA_E2E", SOURCE_DATE_EPOCH="1704164640"))
    return next(event["executable"] for event in map(json.loads, build.splitlines())
                if event.get("executable") and event["target"]["name"] == "media-finder")


def exercise(binary, home):
    env = dict(os.environ, HOME=str(home), CFFIXED_USER_HOME=str(home),
               ALLMEDIA_E2E_HOME=str(home), MEDIA_FINDER_KEYWORDS_ONLY="1")
    for provider in ("PLEX", "MUSIC_ASSISTANT"):
        for key in ("BASE_URL", "TOKEN"):
            env.pop(f"{provider}_{key}", None)
    music = home / "Music"
    music.mkdir()
    source = music / "Aurora.wav"
    with wave.open(str(source), "wb") as audio:
        audio.setparams((1, 2, 8000, 0, "NONE", "not compressed"))
        audio.writeframes(bytes(1600))
    support = home / "Library/Application Support/aLLMedia"
    for reopen in (False, True):
        args = [] if reopen else [f"music={music}"]
        output = subprocess.check_output([binary, *args], env=dict(env, ALLMEDIA_REOPEN=str(int(reopen))),
                                         text=True, timeout=40)
        assert "PASS AppKit E2E" in output
        history = json.loads((support / "chats-v1.json").read_text())
        assert len(history["tabs"]) == 2
        for turn in history["tabs"][0]["turns"]:
            for item in turn.get("items", []):
                assert set(item) <= {"title", "detail", "source"}
        if not reopen:
            assert history["selected"] == 1 and history["tabs"][1]["draft"] == "Unsent 🎵"
            saved, = (support / "Media/music").glob("*/Aurora.wav")
            assert saved.read_bytes() == source.read_bytes()
            downloads = support / "Torrents/Media-fixture"
            downloads.mkdir(parents=True)
            (downloads / "Sunset.wav").write_bytes(source.read_bytes())
            source.unlink()
        else:
            assert history["selected"] == 0
            assert "Aurora" in history["tabs"][0]["turns"][-1]["answer"]
    print("PASS footer build time, private search, media save, restart without original, tab restore and local reply")


if __name__ == "__main__":
    os.chdir(Path(__file__).resolve().parents[1])
    with tempfile.TemporaryDirectory() as directory:
        home = Path(directory).resolve()
        exercise(build(home), home)

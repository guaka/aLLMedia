"""Prepare only requested Kokoro artifacts. No downloads in the default build."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
from zipfile import ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parents[2]
CACHE = ROOT / ".local/speech"
CACHE.mkdir(parents=True, exist_ok=True)
BASE = "https://github.com/k2-fsa/sherpa-onnx/releases/download/"
PT = "https://github.com/buchwandler/kokoro-onnx-models/releases/download/model-files-portuguese-eu-pt-v1.0-r3/"


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def fetch(name, url, sha):
    dest = CACHE / name
    if not dest.exists():
        tmp = dest.with_suffix(".part")
        subprocess.run(["curl", "-fLsS", "--proto", "=https", "--retry", "2", url, "-o", tmp], check=True)
        if digest(tmp) != sha:
            raise ValueError(f"Checksum mismatch: {name}")
        tmp.replace(dest)
    if digest(dest) != sha:
        raise ValueError(f"Remove damaged {dest}")
    return dest


def pack(name, entries):
    dest = CACHE / f"{name}.amvoice"
    with ZipFile(dest, "w") as archive:
        for key, path in sorted(entries.items()):
            info = ZipInfo(key)
            info.create_system = 3
            with archive.open(info, "w") as out, path.open("rb") as src:
                shutil.copyfileobj(src, out)
    print(dest, digest(dest))


def prepare(target):
    if target in ("install-multi", "install-pt"):
        key = target.removeprefix("install-")
        prepare(key)
        dest = Path.home() / "Library/Application Support/aLLMedia/Kokoro"
        if key == "pt":
            if not (dest / "tokens.txt").exists():
                raise ValueError("Install multi first")
            dest /= "pt"
        if dest.exists():
            raise ValueError(f"{dest} already exists")
        stage = dest.with_suffix(".installing")
        stage.mkdir(parents=True)
        with ZipFile(CACHE / f"{key}.amvoice") as z:
            z.extractall(stage)
        stage.rename(dest)
    elif target == "multi":
        name = "kokoro-int8-multi-lang-v1_0"
        archive = fetch("multi.tar.bz2", BASE + f"tts-models/{name}.tar.bz2",
                        "986f8279096a8feeba7debbb229c9d878cb52caed46ad53279b2a0557bf121d7")
        with tarfile.open(archive) as tar:
            tar.extractall(CACHE, filter="data")
        folder = CACHE / name
        files = {f: folder / f for f in ["model.int8.onnx", "voices.bin", "tokens.txt", "LICENSE"]}
        files.update({p.relative_to(folder).as_posix(): p for p in (folder / "espeak-ng-data").rglob("*") if p.is_file()})
        pack(target, files)
    elif target == "pt":
        pack(target, {
            "pt.onnx": fetch("pt.onnx", PT + "kokoro-portuguese-eu-pt-v1.0.onnx",
                             "05c232c1a5c294afebb23656cef11d2c35e08191ce36a5904d72938e8b213ba8"),
            "pt.bin": fetch("pt.bin", PT + "voices-portuguese-eu-pt-v1.0.raw.bin",
                            "6b91a570c1fe57d4af8ddde39a37d0fb3ebfcdfad7a8621ca0479ae18f53e3c3")
        })
    elif target in ("android", "ios", "mac"):
        fetch("sherpa.h", "https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v1.13.8/sherpa-onnx/c-api/c-api.h",
              "2a1b95084be8fd1deb3228fcad2fd3f7f0258b64582f7402281ec174c7b7f4ce")
        if target == "ios":
            return
        platform, sha = {
            "android": ("android", "2ff63469a71cb6009aa2e3ed5f4a670f8abdcbe4bb9ffd23776afc792a6b4f44"),
            "mac": ("osx-universal2-shared-lib", "c1cca5b4a1867543e27d42fbea513983e73f629d0aa53b43b51555a71d2108d9")
        }[target]
        archive = fetch(target + "-sherpa.tar.bz2", BASE + f"v1.13.8/sherpa-onnx-v1.13.8-{platform}.tar.bz2", sha)
        with tarfile.open(archive) as tar:
            tar.extractall(CACHE, filter="data")
        if target == "mac":
            return
        ndk = Path(os.environ.get("ANDROID_NDK_HOME") or os.environ["ANDROID_HOME"] + "/ndk/27.2.12479018")
        tools = ndk / "toolchains/llvm/prebuilt" / (os.uname().sysname.lower() + "-x86_64") / "bin"
        src = Path(__file__).resolve().parent
        for abi, arch in [("arm64-v8a", "aarch64"), ("x86_64", "x86_64")]:
            out = CACHE / "android" / abi
            out.mkdir(parents=True, exist_ok=True)
            for lib in ["libsherpa-onnx-c-api.so", "libonnxruntime.so"]:
                shutil.copy(CACHE / "jniLibs" / abi / lib, out)
            subprocess.run([tools / f"{arch}-linux-android26-clang", "-fPIC", "-shared", "-O2",
                            "-I", CACHE, src / "kokoro.c", src / "jni.c", "-L", out,
                            "-lsherpa-onnx-c-api", "-Wl,-z,max-page-size=16384", "-o", out / "libspeech.so"], check=True)
    else:
        raise SystemExit("Choose android, ios, mac, multi or pt")


for target in sys.argv[1:]:
    prepare(target)

"""Optional phone CPU backend using the same llama.cpp version as desktop."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import zipfile

root = Path(__file__).resolve().parents[2]
cache = root / ".local"
cache.mkdir(exist_ok=True)
ios = sys.argv[1] == "ios"
name, url, sha = (
    ("llama-xc.zip", "https://github.com/ggml-org/llama.cpp/releases/download/b13735/llama-b13735-xcframework.zip",
     "5fadbd0e2ed55e9899d5e2e224d746d1477999aedacfa9fc2c25e36daaa19c7f") if ios else
    ("llama-src.tgz", "https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/b13735",
     "cd90709e82c94df2d7499e7fd6fec15b5f4e5025eda783f79bbd0e739aa78430"))
archive = cache / name
if not archive.exists():
    subprocess.run(["curl", "-fsSL", "--proto", "=https", url, "-o", archive], check=True)
with archive.open("rb") as f:
    if hashlib.file_digest(f, "sha256").hexdigest() != sha:
        raise ValueError(f"Invalid {archive}")
if ios:
    with zipfile.ZipFile(archive) as z:
        z.extractall(cache)
    sys.exit(0)

src = cache / "llama.cpp-b13735"
if not src.exists():
    with tarfile.open(archive) as tar:
        tar.extractall(cache, filter="data")
ndk = Path(os.environ.get("ANDROID_NDK_HOME") or os.environ["ANDROID_HOME"] + "/ndk/27.2.12479018")
tools = ndk / "toolchains/llvm/prebuilt" / (os.uname().sysname.lower() + "-x86_64") / "bin"
for abi, arch in [("x86_64", "x86_64"), ("arm64-v8a", "aarch64")]:
    build = cache / f"llama-{abi}"
    out = cache / "assistant" / abi
    out.mkdir(parents=True, exist_ok=True)
    options = ["-DGGML_" + flag + "=OFF" for flag in ["AVX", "AVX2", "FMA", "F16C", "BMI2"]] if abi == "x86_64" else []
    subprocess.run(["cmake", "-S", src, "-B", build, "-G", "Ninja",
        f"-DCMAKE_TOOLCHAIN_FILE={ndk}/build/cmake/android.toolchain.cmake",
        f"-DANDROID_ABI={abi}", "-DANDROID_PLATFORM=android-26", "-DGGML_NATIVE=OFF", "-DGGML_OPENMP=OFF",
        *options, "-DLLAMA_BUILD_COMMON=OFF", "-DBUILD_SHARED_LIBS=OFF", "-DCMAKE_BUILD_TYPE=Release",
        "-DCMAKE_CXX_FLAGS_RELEASE=-O1 -DNDEBUG", "-DCMAKE_POSITION_INDEPENDENT_CODE=ON"], check=True)
    subprocess.run(["cmake", "--build", build, "--target", "llama", "-j", "3"], check=True)
    cc = tools / f"{arch}-linux-android26-clang"
    subprocess.run([cc, "-fPIC", "-O2", "-I", src/"include", "-I", src/"ggml/include",
        "-c", root/"plugins/assistant/assistant.c", "-o", build/"assistant.o"], check=True)
    subprocess.run([str(cc)+"++", "-shared", "-static-libstdc++", "-Wl,-z,max-page-size=16384",
        build/"assistant.o", "-Wl,--start-group", build/"src/libllama.a",
        *sorted((build/"ggml/src").glob("libggml*.a")), "-Wl,--end-group", "-llog", "-ldl", "-lm",
        "-Wl,--no-undefined", "-Wl,--strip-debug", "-o", out/"libassistant.so"], check=True)

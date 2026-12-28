"""Generate an optional XcodeGen overlay. The standard project stays offline."""
import json
import os
from pathlib import Path
import subprocess

os.chdir(Path(__file__).parent)
sources, deps, packages = [], [], {}
flags = ["$(inherited)"]
if os.getenv("AM_KOKORO"):
    subprocess.run(["python3", "../../plugins/speech/prepare.py", "ios"], check=True)
    flags.append("AM_KOKORO")
    sources.extend("../../plugins/speech/" + f for f in ["kokoro.c", "Narrator.m"])
    packages["Sherpa"] = {"url": "https://github.com/k2-fsa/sherpa-onnx", "exactVersion": "1.13.8"}
    deps.append({"package": "Sherpa", "product": "sherpa-onnx"})
if os.getenv("AM_ASSISTANT"):
    subprocess.run(["python3", "../../plugins/assistant/build.py", "ios"], check=True)
    flags.append("AM_ASSISTANT")
    sources.append("../../plugins/assistant/assistant.c")
    deps.append({"framework": "../../.local/build-apple/llama.xcframework", "embed": True})

settings = {"GCC_PREPROCESSOR_DEFINITIONS": flags, "SWIFT_ACTIVE_COMPILATION_CONDITIONS": flags,
            "HEADER_SEARCH_PATHS": "$(inherited) $(SRCROOT)/../../.local/speech"}
spec = {"include": ["project.yml"], "packages": packages, "targets": {"aLLMedia": {
    "sources": sources, "dependencies": deps, "settings": {"base": settings}}}}
Path("plugins.json").write_text(json.dumps(spec))
subprocess.run(["sh", "build-core.sh"], check=True)
subprocess.run(["xcodegen", "generate", "--spec", "plugins.json"], check=True)

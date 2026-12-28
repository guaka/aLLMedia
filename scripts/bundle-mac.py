"""Assemble the two --features mac-app release builds into a universal offline app."""
import hashlib
import os
import plistlib
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

local = Path('.local')
signer = os.environ.get('RCODESIGN', 'rcodesign')
out = local / 'releases'
out.mkdir(parents=True, exist_ok=True)


def check(path, digest):
    with path.open('rb') as f:
        if hashlib.file_digest(f, 'sha256').hexdigest() != digest:
            raise ValueError(f'Checksum failed for {path}')


def universal(dest):
    # FAT_MAGIC header with two 16 KiB aligned Mach-O slices.
    data = bytearray(struct.pack('>II', 0xCAFEBABE, 2) + bytes(40))
    for i, arch in enumerate(('x86_64', 'aarch64')):
        binary = Path(f'target/{arch}-apple-darwin/release/media-finder').read_bytes()
        magic, cpu, subtype = struct.unpack_from('<III', binary)
        assert magic == 0xfeedfacf and cpu == (0x1000007, 0x100000c)[i]
        data.extend(bytes(-len(data) % 16384))
        struct.pack_into('>IIIII', data, 8 + 20*i, cpu, subtype, len(data), len(binary), 14)
        data.extend(binary)
    dest.write_bytes(data)
    dest.chmod(0o755)


helper = local/'yt-dlp_macos'
check(helper,'1f5896e8d8f6a29c97ce1b9831923284cbe852d086a52b9d7286065e5bbed619')
check(local/'model','ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a')
check(local/'mac.tar.gz','2a8e235b089ba4153fda75624be15b431543e180b1824c9f8c4ea7cc7567d578')
with tempfile.TemporaryDirectory(dir=local) as work:
    app = Path(work)/'aLLMedia.app'
    contents = app/'Contents'
    res = contents/'Resources'
    helpers = contents/'Helpers'
    for folder in (res/'.local', res/'scripts', helpers, contents/'MacOS'):
        folder.mkdir(parents=True)
    exe = contents/'MacOS'/'aLLMedia'
    universal(exe)
    shutil.copyfile(helper,helpers/'yt-dlp')
    (helpers/'yt-dlp').chmod(0o755)
    shutil.copyfile('scripts/yt-dlp-LICENSE.txt',res/'yt-dlp-LICENSE.txt')
    info = dict(CFBundleName='aLLMedia', CFBundleDisplayName='aLLMedia',
                CFBundleExecutable='aLLMedia', CFBundlePackageType='APPL',
                CFBundleIdentifier='local.allmedia.desktop', CFBundleVersion='4',
                CFBundleShortVersionString='0.1.3', CFBundleInfoDictionaryVersion='6.0',
                CFBundleIconFile='AppIcon.icns', NSHighResolutionCapable=True,
                LSMinimumSystemVersion='12.0', NSPrincipalClass='NSApplication',
                NSAppTransportSecurity=dict(NSAllowsLocalNetworking=True))
    (contents/'Info.plist').write_bytes(plistlib.dumps(info))
    shutil.copyfile('scripts/AppIcon.icns',res/'AppIcon.icns')
    shutil.copyfile('scripts/search.gbnf',res/'scripts/search.gbnf')
    shutil.copyfile(local/'model',res/'.local/model')
    shutil.copyfile('scripts/fflate-LICENSE.txt',res/'fflate-LICENSE.txt')
    shutil.copyfile('scripts/Qwen-LICENSE.txt',res/'Qwen-LICENSE.txt')
    (res/'Credits.txt').write_text('Qwen3-0.6B by the Qwen team, Apache 2.0. Q4_K_M GGUF by Unsloth.\nhttps://huggingface.co/unsloth/Qwen3-0.6B-GGUF\nllama.cpp b13735 by the ggml authors (MIT).\n')
    with tarfile.open(local/'mac.tar.gz') as archive:
        root = 'llama-b13735/'
        (res/'llama-LICENSE.txt').write_bytes(archive.extractfile(root+'LICENSE').read())
        libs = ['ggml','ggml-base','ggml-cpu','ggml-blas','ggml-metal','ggml-rpc','llama','llama-common']
        for name in ['llama-completion','libllama-completion-impl.dylib'] + [f'lib{x}.1.dylib' for x in libs]:
            path = helpers/name
            path.write_bytes(archive.extractfile(root+name).read())
            path.chmod(0o755)
    if sys.platform == 'darwin' and 'RCODESIGN' not in os.environ:
        # Sign nested code first so the outer seal covers its final signatures.
        for path in [*helpers.iterdir(), app]:
            subprocess.run(['/usr/bin/codesign', '--force', '--sign', '-', str(path)], check=True)
        subprocess.run(['/usr/bin/codesign', '--verify', '--deep', '--strict', str(app)], check=True)
    else:
        subprocess.run([signer,'sign',str(app)],check=True)
    from check_macho import verify_binary
    for binary in [exe, *helpers.iterdir()]:
        verify_binary(binary)
    dest = out/'aLLMedia-0.1.3-macOS.zip'
    with ZipFile(dest,'w',ZIP_DEFLATED,compresslevel=2) as z:
        for path in sorted(app.rglob('*')):
            if path.is_file():
                z.write(path,path.relative_to(work))
    print(dest, dest.stat().st_size)

"""Run the native text reader against generated EPUBs without opening a window."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
from reader_fixtures import fixtures


with tempfile.TemporaryDirectory() as work:
    exe = Path(os.environ.get('COVERAGE_DIR', work)) / 'reader'
    subprocess.run(['clang', *sys.argv[1:], '-fobjc-arc', '-fblocks', '-Isrc/mac', 'tests/reader.m', 'src/mac/Reader.m',
                    '-framework', 'AppKit', '-framework', 'Foundation', '-larchive', '-o', exe], check=True)
    paths = fixtures(work)
    subprocess.run([exe, *paths, Path(work) / 'expected.json'], check=True)

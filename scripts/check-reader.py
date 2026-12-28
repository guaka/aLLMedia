"""Run the native text reader against generated EPUBs without opening a window."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
from zipfile import ZipFile, ZIP_DEFLATED


def book(path, text):
    with ZipFile(path, 'w', ZIP_DEFLATED) as z:
        z.writestr('META-INF/container.xml', '<container><rootfile full-path="Book/content.opf"/></container>')
        z.writestr('Book/content.opf', '''<package xmlns="http://www.idpf.org/2007/opf">
            <manifest><item id="b" href="b.xhtml"/><item id="a" href="Text/../a%201.xhtml#heading"/></manifest>
            <spine><itemref idref="a"/><itemref idref="b"/><itemref idref="a"/></spine></package>''')
        z.writestr('Book/a 1.xhtml', text)
        z.writestr('Book/b.xhtml', '<html><body><h1>Chapter Two</h1></body></html>')


with tempfile.TemporaryDirectory() as work:
    exe = Path(os.environ.get('COVERAGE_DIR', work)) / 'reader'
    subprocess.run(['clang', *sys.argv[1:], '-fobjc-arc', '-fblocks', '-Isrc/mac', 'tests/reader.m', 'src/mac/Reader.m',
                    '-framework', 'AppKit', '-framework', 'Foundation', '-larchive', '-o', exe], check=True)
    paths = [Path(work) / (name + '.epub') for name in ('text', 'entity', 'large')]
    book(paths[0], '''<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Introduction</h1>
         <div>Before <span>the paragraph.</span><p>Hello!</p>After <em>it</em>.</div>
         <script>bad()</script><p hidden="">secret</p><img src="https://invalid.example/image"/>
         <div>One<br/>Two</div></body></html>''')
    book(paths[1], '<!DOCTYPE html [<!ENTITY x "bad">]><html><body>&x;</body></html>')
    book(paths[2], '<html><body>' + 'a' * (4 * 1024 * 1024) + '</body></html>')
    subprocess.run([exe, *paths], check=True)

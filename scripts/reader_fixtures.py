"""Generate identical offline reader inputs for Mac, iOS and Android."""
from pathlib import Path
import json
import sys
import wave
from zipfile import ZipFile, ZIP_DEFLATED


def book(path, text):
    with ZipFile(path, 'w', ZIP_DEFLATED) as z:
        z.writestr('META-INF/container.xml', '<container><rootfile full-path="Book/content.opf"/></container>')
        z.writestr('Book/content.opf', '''<package xmlns="http://www.idpf.org/2007/opf">
            <manifest><item id="b" href="b.xhtml"/><item id="a" href="Text/../a%201.xhtml#heading"/></manifest>
            <spine><itemref idref="a"/><itemref idref="b"/><itemref idref="a"/></spine></package>''')
        z.writestr('Book/a 1.xhtml', text)
        z.writestr('Book/b.xhtml', '<html><body><h1>Chapter Two</h1></body></html>')


def fixtures(work):
    expected = ["Introduction", "Before the paragraph.", "Hello!", "After it.", "One\nTwo", "Chapter Two"]
    (Path(work) / 'expected.json').write_text(json.dumps(expected))
    paths = [Path(work) / (name + '.epub') for name in ('text', 'entity', 'large')]
    book(paths[0], '''<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Introduction</h1>
         <div>Before <span>the paragraph.</span><p>Hello!</p>After <em>it</em>.</div>
         <script>bad()</script><p hidden="">secret</p><img src="https://invalid.example/image"/>
         <div>One<br/>Two</div></body></html>''')
    book(paths[1], '<!DOCTYPE html [<!ENTITY x "bad">]><html><body>&x;</body></html>')
    book(paths[2], '<html><body>' + 'a' * (4 * 1024 * 1024) + '</body></html>')
    body = ''.join(f'<p>Paragraph {i}</p>' for i in range(120))
    book(Path(work) / 'scroll.epub', f'<html><body>{body}</body></html>')
    return paths


if __name__ == '__main__':
    directory = Path(sys.argv[1])
    directory.mkdir(parents=True, exist_ok=True)
    fixtures(directory)
    with wave.open(str(directory / 'silence.wav'), 'wb') as audio:
        audio.setparams((1, 2, 8000, 0, 'NONE', 'not compressed'))
        audio.writeframes(bytes(160000))

"""Bundle the compiled UI with source for local compilation on macOS."""
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import subprocess

dist = Path('dist')
preview = dist.joinpath('index.html').read_text().replace(
    '<script type="module" crossorigin src="/app.js"></script>',
    '<script type="module">' + dist.joinpath('app.js').read_text() + '</script>'
).replace('<link rel="stylesheet" crossorigin href="/app.css">',
          '<style>' + dist.joinpath('app.css').read_text() + '</style>')
assert 'src="/app.js"' not in preview and 'href="/app.css"' not in preview
preview = preview.replace('<head>', """<head>
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; media-src blob:; frame-src 'none'; connect-src https://pipedapi.ducks.party https://openlibrary.org https://api.tvmaze.com https://en.wikipedia.org; script-src 'unsafe-inline'; style-src 'unsafe-inline'">""")
dist.joinpath('Preview.html').write_text(preview)
tracked = subprocess.check_output(['git', 'ls-files', '-z']).decode().split('\0')
with ZipFile(dist / 'aLLMedia-Mac.zip', 'w', ZIP_DEFLATED) as bundle:
    for name in filter(None, tracked):
        bundle.write(name, 'aLLMedia/' + name)
    for name in ('app.js', 'app.css', 'index.html'):
        bundle.write(dist / name, 'aLLMedia/dist/' + name)
    bundle.write(dist / 'Preview.html', 'aLLMedia/Preview.html')

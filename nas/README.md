# aLLMedia for a NAS

The `allmedia` binary includes a web interface. It scans selected local folders into an in-memory SQLite index. It reads originals in place and never writes to media folders. It needs no cloud account, outbound requests, browser extensions, desktop app or language model.

## Run

On Linux or macOS with Rust 1.91 and a C compiler, run `cargo install --locked --path nas` from the repository root. Or extract the Linux x86-64 archive and use `./allmedia` in place of `allmedia`.

```sh
allmedia serve --dir /mnt/books --dir "/mnt/Family videos" --browse /mnt/music
```

Open **http://127.0.0.1:8787**. Stop with Ctrl+C.

- `--dir` immediately indexes a directory and its descendants. Repeat it or use positional paths: `allmedia serve /mnt/books /mnt/music`.
- `--browse` makes the named tree available to everyone with server access. In **Folders**, open a subdirectory and choose **Add this folder**. Use **Remove** to drop it from the index. Folder choices made in the browser last until restart. Put recurring selections in the startup command.
- **Rescan library** rebuilds the index after files change. This invalidates previous stream URLs. A failed scan leaves the previous index intact. Scans are synchronous. Each directory scan accepts up to 49,999 entries and recurses to depth 24; select smaller subfolders separately for larger collections. Hidden files and symlinks are skipped.
- Stream original audio and video, seek with HTTP byte ranges, open PDFs or download EPUBs. There is no transcoding. Formats depend on the browser. The server serves files to authorized users; read-only does not prevent copying.

For JSON search without starting a server:

```sh
allmedia search --dir /mnt/music --kind music --query "blue sky"
```

Kinds: `any`, `book`, `movie`, `series`, `music`. Results are sorted by title. Use `--offset 100` for the next page when `more` is true.

## Network and permissions

The default listener is local to the server. On a NAS, use `ssh -N -L 8787:127.0.0.1:8787 user@nas` from your computer and open the same local URL. Set `ALLMEDIA_PASSWORD` on a shared machine. HTTP Basic authentication uses the username `allmedia` and a password of at least 12 characters. A non-loopback bind requires the password:

```sh
read -rs -p "Password: " ALLMEDIA_PASSWORD
export ALLMEDIA_PASSWORD
allmedia serve --bind 0.0.0.0:8787 --browse /mnt/media
```

HTTP alone does not encrypt credentials or media. Use a secure tunnel or a TLS reverse proxy, firewall the direct port, and avoid exposing it to the public internet. For a loopback upstream, set the forwarded Host to `127.0.0.1:8787`. All users share one library session. Only grant access to trusted directories. Run as an unprivileged user with read and directory traversal permissions. Avoid shares that untrusted users can modify during scans.

## Docker Compose

From the repository root, export `ALLMEDIA_PASSWORD` as above, then:

```sh
export MEDIA_DIR=/mnt/media
docker compose -f nas/compose.yml up --build -d
```

The sample binds the published port to localhost, disables writes to the container filesystem and mounts the media directory read-only. The container runs as UID/GID 65534. Adjust this for your NAS if that account cannot read the share. To select folders from the browser, set `command: ["--browse", "/media"]` on the service instead of indexing the entire mount. Add more read-only mounts and repeat `--dir` or `--browse` in `command` as needed.

## Checks

```sh
cargo test --locked --manifest-path nas/Cargo.toml
cargo build --locked --release --manifest-path nas/Cargo.toml
node nas/test.cjs
```

The browser check needs Node 20+, Playwright and its Chromium installation. It launches an ephemeral authenticated loopback server and generates local fixtures.

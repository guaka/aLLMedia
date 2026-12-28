#!/bin/sh
set -eu
# No fallback to a bare executable if sandbox-exec or the policy fails.
ulimit -c 0
ulimit -t 35
root=$(pwd -P)
runtime="${MF_RUNTIME:?}"
if [ "${MF_MODE:-search}" = chat ]; then
  set -- -n 160
else
  set -- -n 100 --grammar-file "$root/scripts/search.gbnf"
fi
exec /usr/bin/sandbox-exec \
  -D "RUNTIME=$runtime" -D "BIN=$runtime/llama-completion" \
  -D "MODEL=$root/.local/model" -D "GRAMMAR=$root/scripts/search.gbnf" \
  -p '(version 1)
    (deny default)
    (allow process-exec (literal (param "BIN")))
    (allow sysctl-read)
    (allow file-read-metadata)
    ; dyld opens the root directory on startup. Do not grant subtree access.
    (allow file-read-data (literal "/"))
    (allow file-read* file-map-executable
      (subpath "/System/Library") (subpath "/usr/lib")
      (subpath "/private/var/db/dyld") (subpath (param "RUNTIME")))
    (allow file-read* (literal (param "MODEL")) (literal (param "GRAMMAR"))
      (literal "/dev/stdin") (literal "/dev/fd/0")
      (literal "/dev/null") (literal "/dev/urandom") (literal "/dev/random"))' \
  "$runtime/llama-completion" -m "$root/.local/model" --offline --no-warmup -no-cnv \
  --device none -ngl 0 --no-display-prompt --temp 0 -t 2 -c 1024 "$@" -f /dev/stdin

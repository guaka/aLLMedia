#!/bin/sh
set -eu
# No network, host home, project, library, writable mounts or inherited environment.
if [ "${MF_MODE:-search}" = chat ]; then
  set -- -n 160
else
  set -- -n 100 --grammar-file /search.gbnf
fi
exec /usr/bin/prlimit --as=3221225472 --cpu=35 --core=0 -- \
 /usr/bin/bwrap --unshare-all --die-with-parent --new-session --clearenv \
 --ro-bind /usr/lib /usr/lib --symlink usr/lib /lib --symlink usr/lib64 /lib64 \
 --ro-bind /usr/lib64 /usr/lib64 --proc /proc --dev /dev \
 --ro-bind "$PWD/.local/llama" /runtime --ro-bind "$PWD/.local/model" /model.gguf \
 --ro-bind "$PWD/scripts/search.gbnf" /search.gbnf --chdir /runtime \
 --setenv LD_LIBRARY_PATH /runtime --setenv HOME / --setenv OMP_NUM_THREADS 2 \
 /runtime/llama-completion -m /model.gguf --offline --no-warmup -no-cnv \
 --no-display-prompt --temp 0 -t 2 -c 1024 "$@" -f /dev/stdin

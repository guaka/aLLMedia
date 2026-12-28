#!/bin/sh
# Respond to the same URL arguments as curl, without external requests.
set -eu
for url do :; done
case "$url" in
  https://archive.org/advancedsearch.php*)
    printf '%s' '{"response":{"docs":[{"identifier":"sample","title":"Blue","mediatype":"audio","licenseurl":"https://creativecommons.org/publicdomain/mark/1.0/"}]}}'
    ;;
  https://archive.org/metadata/withdrawn)
    printf '%s' '{"metadata":{"identifier":"withdrawn"},"is_dark":true}'
    ;;
  https://v3.sg.media-imdb.com/suggestion/b/blue.json)
    printf '%s' '{"d":[{"qid":"movie"},{"qid":"movie","id":"tt1234567","l":"Blue","y":2001}]}'
    ;;
  https://v3.sg.media-imdb.com/suggestion/g/green.json)
    printf '%s' '{"d":[]}'
    ;;
  https://en.wikipedia.org/*)
    printf '%s' '{"pages":[{"id":42,"title":"Red (film)"}]}'
    ;;
  https://api.tvmaze.com/*)
    printf '%s' '[{"show":{"id":12,"name":"Blue","premiered":"2002-01-01","language":"English"}}]'
    ;;
  https://pipedapi.ducks.party/*)
    printf '%s' '{"items":[{"type":"stream","title":"Blue","url":"/watch?v=12345678901"}]}'
    ;;
  https://openlibrary.org/*)
    printf '%s' '{"docs":[{"key":"/works/OL1W","title":"Blue","ebook_access":"public","id_project_gutenberg":["42"]}]}'
    ;;
  https://www.gutenberg.org/cache/epub/42/pg42-images-3.epub)
    printf 'PK\003\004%026d%sPK\005\006%018d' 0 'mimetypeapplication/epub+zipMETA-INF/container.xml' 0
    ;;
  *) exit 1 ;;
esac

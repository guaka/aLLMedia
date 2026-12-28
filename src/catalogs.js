import { titles, searchTerms, fetchJson } from "./youtube.js";

export const providers = {
  movie: { name: "Movies · Wikipedia", search: "JustWatch US", param: "watch" },
  series: { name: "Series · TVmaze", search: "JustWatch US", param: "watch" },
  book: {
    name: "Books · Open Library",
    search: "Open Library",
    param: "books",
  },
  music: { name: "YouTube", search: null },
};

export function intent(raw, filter) {
  const text = raw
    .trim()
    .replace(/^(?:find|show me|get me|search for)\s+/i, "");
  const prefix = text.match(
    /^(?:(?:watch|read|play)\s+)?(?:(?:the|a|an)\s+)?(movie|film|tv series|tv show|series|show|book|novel|album|song|track|music)\s+(.+)$/i,
  );
  let term = text,
    kind = "any";
  if (prefix) {
    const type = prefix[1].toLowerCase();
    kind = /movie|film/.test(type)
      ? "movie"
      : /series|show/.test(type)
        ? "series"
        : /book|novel/.test(type)
          ? "book"
          : "music";
    term = prefix[2];
  } else if (/^(play|listen to|put on)\s/i.test(text)) kind = "music";
  else if (/^read\s+/i.test(text)) {
    kind = "book";
    term = text.slice(5);
  } else if (/^watch\s+/i.test(text)) {
    kind = "screen";
    term = text.slice(6);
  }
  if (filter !== "any") kind = filter;
  term = searchTerms(term);
  if (!term) term = raw.trim();
  return {
    term,
    kinds:
      kind === "any"
        ? Object.keys(providers)
        : kind === "screen"
          ? ["movie", "series"]
          : [kind],
  };
}

export function link(dest) {
  if (/^tt[0-9]{7,12}$/.test(dest.imdb))
    return "https://www.imdb.com/title/" + dest.imdb + "/";
  if (/^[0-9]{1,12}$/.test(dest.read))
    return "https://www.gutenberg.org/ebooks/" + dest.read + ".html.images";
  if (dest.watch)
    return (
      "https://www.justwatch.com/us/search?q=" + encodeURIComponent(dest.watch)
    );
  if (dest.books)
    return "https://openlibrary.org/search?q=" + encodeURIComponent(dest.books);
  if (/^OL[0-9]+W$/.test(dest.book))
    return "https://openlibrary.org/works/" + dest.book;
  if (/^[0-9]+$/.test(dest.series))
    return "https://www.tvmaze.com/shows/" + dest.series;
  if (/^[0-9]+$/.test(dest.movie))
    return "https://en.wikipedia.org/?curid=" + dest.movie;
  throw Error("Invalid destination");
}

export async function lookup(kind, term, signal) {
  if (kind === "music")
    return (await titles(term, signal)).map((v) => ({
      video: v.video,
      title: v.title,
      detail: v.author,
      dest: null,
    }));
  const entries = new Map();
  function add(id, title, detail, pg) {
    if (
      typeof title !== "string" ||
      !title.trim() ||
      entries.has(id) ||
      entries.size >= 8
    )
      return;
    const dest = { [kind]: String(id) };
    link(dest);
    entries.set(id, {
      pg,
      title: title.slice(0, 200),
      detail: detail.slice(0, 160),
      dest,
    });
  }
  const q = encodeURIComponent(term);
  if (kind === "book") {
    const data = await fetchJson(
      "https://openlibrary.org/search.json?q=" +
        q +
        "&limit=8&fields=key,title,author_name,first_publish_year,ebook_access,id_project_gutenberg",
      signal,
    );
    for (const row of data.docs) {
      const id = /^\/works\/(OL[0-9]+W)$/.exec(row?.key)?.[1];
      const pg =
        row.ebook_access === "public" &&
        row.id_project_gutenberg?.find?.(
          (n) => typeof n === "string" && /^[1-9][0-9]{0,8}$/.test(n),
        );
      if (id)
        add(
          id,
          row.title,
          [row.author_name?.[0], row.first_publish_year]
            .filter(Boolean)
            .join(" · "),
          pg,
        );
    }
  } else if (kind === "series") {
    const data = await fetchJson(
      "https://api.tvmaze.com/search/shows?q=" + q,
      signal,
    );
    for (const { show } of data) {
      if (Number.isSafeInteger(show?.id) && show.id > 0)
        add(
          show.id,
          show.name,
          [show.premiered?.slice(0, 4), show.language, show.status]
            .filter(Boolean)
            .join(" · "),
        );
    }
  } else if (kind === "movie") {
    const data = await fetchJson(
      "https://en.wikipedia.org/w/rest.php/v1/search/page?q=" +
        q +
        "%20film&limit=12",
      signal,
    );
    for (const page of data.pages) {
      if (
        Number.isSafeInteger(page?.id) &&
        page.id > 0 &&
        /\bfilm\b/i.test(page.title + " " + page.description) &&
        !/(film series|film director|film franchise|filmography|list of |disambiguation)/i.test(
          page.title + " " + page.description,
        )
      ) {
        add(page.id, page.title, page.description || "Film");
      }
    }
  }
  return [...entries.values()].sort((a, b) => Number(!!b.pg) - Number(!!a.pg));
}

export function followUp(input, previous, filter) {
  const words = input
    .toLowerCase()
    .trim()
    .replace(/[?.!]+$/, "");
  if (previous) {
    const type = words.match(
      /^(?:(?:what about|how about|show me|only|just|and|now|no,?) )?(?:the )?(movies?|films?|books?|novels?|tv shows?|series|music|songs?|all media)(?: version)?(?: instead| only| too)?$/,
    );
    if (type) {
      const k = type[1];
      const next = /movie|film/.test(k)
        ? "movie"
        : /book|novel/.test(k)
          ? "book"
          : /show|series/.test(k)
            ? "series"
            : /music|song/.test(k)
              ? "music"
              : "any";
      return {
        term: previous.term,
        kinds: next === "any" ? Object.keys(providers) : [next],
        refined: true,
      };
    }
    const year = words.match(
      /^(?:the |from |the one from )?((?:18|19|20)\d\d)(?: one| version| instead)?$/,
    );
    if (year)
      return {
        term: previous.term.replace(/\s+\d{4}$/, "") + " " + year[1],
        kinds: previous.kinds,
        refined: true,
      };
  }
  return intent(input, filter);
}

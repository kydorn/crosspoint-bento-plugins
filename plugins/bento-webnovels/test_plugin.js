// Checks for the plugin's title parsing, chapter ranges, book order and author index: node test_plugin.js
globalThis.CrossPoint = { registerPlugin: () => {} }; // the plugin registers itself; the checks only use the pure helpers
const assert = require("assert");
const h = require("./plugin.js");

// The series name comes from the post titles
assert.equal(h.pwSeriesOf("Awakening in the Altered World — Chapter 96"), "Awakening in the Altered World");
assert.equal(h.pwSeriesOf("Awakening in the Altered World— C2"), "Awakening in the Altered World");
assert.equal(h.pwSeriesOf("Savage Awakening 670. The Final Fight (III)"), "Savage Awakening");
assert.equal(h.pwSeriesOf("Family(60)"), "Family");
assert.equal(h.pwSeriesOf("Marvel : The Fool, 152-153"), "Marvel : The Fool");
assert.equal(h.pwSeriesOf("One Piece: Fishing System Starting with Tohru! Chapter 166-170"), "One Piece: Fishing System Starting with Tohru!");
assert.equal(h.pwSeriesOf("Temporary Workaround for Fanbox Payments (pixivcoban)"), "Temporary Workaround for Fanbox Payments (pixivcoban)");
assert.equal(h.pwSeriesOf("Sword Art Online: The 10,001 Player , Chapter 93-94"), "Sword Art Online: The 10,001 Player"); // a number in the name
assert.equal(h.pwSeriesOf("27 Kasım Canlı Yayın Kaydı"), "27 Kasım Canlı Yayın Kaydı");             // a number in the name
assert.equal(h.pwSeriesOf("Chapter 87 : Lessons in Power"), "");                                    // no series name
// Compact book/chapter markers: B6C72 is book 6, chapter 72 of series "B6C"
assert.equal(h.pwSeriesOf("B6C72 - Broken, Unbowed"), "B6C");
assert.equal(h.pwSeriesOf("B6C1 - Soul Fall"), "B6C");
assert.equal(h.pwSeriesOf("B9C10: The End"), "B9C");
assert.equal(h.pwSeriesOf("AB6C72 - not a marker"), "AB6C72 - not a marker"); // not the B<digits>C<digits> shape
assert.equal(h.pwSeriesOf("B6C72a - not a marker"), "B6C72a - not a marker");

// A typo in the series name is still the same series (the archive is full of them)
assert.ok(h.pwSameSeries("Return of the Runebound Professor", "Return of the Runebond Professor"));
assert.ok(h.pwSameSeries("Return of the Runebound Professor", "Return of the Runeobund Professor"));
assert.ok(h.pwSameSeries("Return of the Runebound Professor", "Return of the Roonbound Professor"));
assert.ok(!h.pwSameSeries("Return of the Runebound Professor", "Savage Awakening"));
assert.ok(!h.pwSameSeries("Family", "Famine"));

// The chapter title is the post title without the series name, however it was spelled
assert.equal(h.pwChapterTitle("Awakening in the Altered World — Chapter 96"), "Chapter 96");
assert.equal(h.pwChapterTitle("Family(60)"), "60");
assert.equal(h.pwChapterTitle("Savage Awakening 670. The Final Fight (III)"), "670. The Final Fight (III)");
assert.equal(h.pwChapterTitle("Return of the Runeobund Professor - Chapter 952"), "Chapter 952");
assert.equal(h.pwChapterTitle("Chapter 3"), "Chapter 3");                                           // no series name in it
assert.equal(h.pwChapterTitle("B6C72 - Broken, Unbowed"), "72 - Broken, Unbowed");                   // subtitle kept

// Chapter numbers, for ranges and for finding posts the search misses
assert.equal(h.chapterNum("Chapter 921: Bad Idea"), 921);
assert.equal(h.chapterNum("Ch. 5"), 5);
assert.equal(h.chapterNum("B6C72 - Broken, Unbowed"), 72);
assert.equal(h.chapterNum("72 - Broken, Unbowed"), 72);       // already stripped of its series
assert.equal(h.chapterNum("670. The Final Fight (III)"), 670);
assert.equal(h.chapterNum("27 Kasım Canlı Yayın Kaydı"), null); // a number in the name, not a chapter
assert.equal(h.chapterNum("Quick Update"), null);

// The link of a book: the creator's posts, filtered by the series
const url = h.pwBookUrl("patreon", "62031128", "Awakening in the Altered World");
assert.equal(url, "https://pawchive.pw/api/v1/patreon/user/62031128?q=Awakening%20in%20the%20Altered%20World");
const p = h.pwParts(url);
assert.equal(p.service, "patreon");
assert.equal(p.creator, "62031128");
assert.equal(p.series, "Awakening in the Altered World");
assert.equal(h.sourceOf(url), "pw");
assert.equal(h.fictionId(url), "pw-patreon-62031128-" + h.hash(h.pwNorm("Awakening in the Altered World")));
assert.equal(h.fictionId(url), h.fictionId(h.pwBookUrl("patreon", "62031128", "awakening in the altered world"))); // same book, other case
assert.equal(h.pwParts("https://pawchive.pw/patreon/user/62031128"), null); // a creator page, not a book

// Royal Road source normalization and ids
const rrUrl = "https://www.royalroad.com/fiction/501/test-novel?source=webnovel";
assert.equal(h.sourceOf(rrUrl), "rr");
assert.equal(h.fictionId(rrUrl), "501");

// A creator whose posts have no series name: the whole feed is one book
const all = h.pwBookUrl("patreon", "65197953", "");
assert.equal(h.pwParts(all).series, "");
assert.equal(h.fictionId(all), "pw-patreon-65197953-" + h.hash(""));

// The posts of a creator, grouped into the series they belong to
const groups = h.pwGroups([
  { service: "patreon", user: "1", title: "My Novel — Chapter 2" },
  { service: "patreon", user: "1", title: "My Novel — Chapter 1" },
  { service: "patreon", user: "1", title: "My Novle — Chapter 3" },   // a typo in the name
  { service: "patreon", user: "1", title: "Other Story, Chapter 1" },
  { service: "fanbox", user: "2", title: "My Novel — Chapter 1" },
]);
assert.equal(groups.length, 3);
assert.equal(groups[0].series, "My Novel");
assert.equal(groups[0].posts.length, 3);            // the typo'd one is the same series
assert.equal(groups[1].series, "Other Story");
assert.equal(groups[2].service, "fanbox");           // the same title, another creator: another book
const typos = h.pwGroups([
  { service: "patreon", user: "1", title: "Return of the Runebound Professor - Chapter 951" },
  { service: "patreon", user: "1", title: "Return of the Runeobund Professor - Chapter 952" },
  { service: "patreon", user: "1", title: "Return of the Runebound Professor - Chapter 953" },
]);
assert.equal(typos.length, 1);
assert.equal(typos[0].series, "Return of the Runebound Professor");   // the name most posts use
assert.equal(typos[0].posts.length, 3);

// The author index keeps only name/service/id, lowercased, and filters by substring
const creators = [
  { id: "1", name: "RinoZ", service: "patreon", favorited: 99, updated: 1 },
  { id: "2", name: "rin", service: "fanbox" },
  { id: "3", name: "ゴールシックス Golsix_R18", service: "patreon" },
  { id: "4", name: "RINOZ", service: "subscribestar" },        // same name, another service
  { id: "5", name: "No Name Is Fine" },
  { name: "missing id" },
  null,
];
const authors = h.authorsFromCreators(creators);
assert.equal(authors.length, 5);
assert.equal(authors[0].name, "rinoz");
assert.deepEqual(Object.keys(authors[0]).sort(), ["favorited", "id", "name", "service", "updated"]);
assert.equal(authors[0].updated, 1);
assert.equal(authors[0].favorited, 99);
assert.equal(authors[2].name, "ゴールシックス golsix_r18");       // unicode lowercased
assert.deepEqual(h.authorMatches(authors, "RINO").map((a) => a.id), ["1", "4"]);
assert.deepEqual(h.authorMatches(authors, "rinoz").map((a) => a.id), ["1", "4"]); // duplicates across services stay
assert.deepEqual(h.authorMatches(authors, "ゴール").map((a) => a.id), ["3"]);
assert.deepEqual(h.authorMatches(authors, "  rIn  ").map((a) => a.id), ["1", "2", "4"]);
assert.deepEqual(h.authorMatches(authors, "rin", "fanbox").map((a) => a.id), ["2"]);       // service filter
assert.deepEqual(h.authorMatches(authors, "rin", "subscribestar").map((a) => a.id), ["4"]);
assert.deepEqual(h.authorMatches(authors, "rin", "any").map((a) => a.id), ["1", "2", "4"]);
assert.deepEqual(h.authorMatches(authors, "zzz"), []);
assert.deepEqual(h.authorMatches(authors, ""), []);
assert.deepEqual(h.authorMatches(authors, "i", "any", 2).map((a) => a.id), ["1", "2"]);

// Ambiguous names rank exact, then prefix, then substring; newest updated first in each rank
const ranked = [
  { id: "1", name: "rinoz", service: "patreon", updated: 100, favorited: 5 },
  { id: "2", name: "rinoz fan club", service: "fanbox", updated: 300, favorited: 50 },
  { id: "3", name: "the rinoz archive", service: "subscribestar", updated: 200, favorited: 10 },
  { id: "4", name: "other", service: "patreon", updated: 999, favorited: 1 },
];
assert.deepEqual(h.authorCandidates(ranked, "rinoz").map((a) => a.id), ["1", "2", "3"]);
const sameName = [
  { id: "a", name: "rinoz", service: "patreon", updated: 100, favorited: 5 },
  { id: "b", name: "rinoz", service: "fanbox", updated: 400, favorited: 7 },
];
assert.deepEqual(h.authorCandidates(sameName, "RinoZ").map((a) => a.id), ["b", "a"]);
assert.deepEqual(h.authorCandidates(ranked, "rinoz", 1).map((a) => a.id), ["1"]);

// The on-card author file is a compact array per creator, and reads back the same list
const authorFile = h.authorsToFile(ranked, "2026-12-10T00:00:00Z");
assert.equal(authorFile.built, "2026-12-10T00:00:00Z");
assert.deepEqual(authorFile.creators[0], ["rinoz", "patreon", "1", 100, 5]);
assert.deepEqual(h.authorsFromFile(authorFile).map((a) => a.id), ["1", "2", "3", "4"]);
assert.deepEqual(h.authorsFromFile({ creators: [["A", "fanbox", 9, 5, 2], null, ["bad"]] }).map((a) => a.id), ["9"]);

// Download folders: default, plain nested paths, bad paths
assert.equal(h.validDownloadDir(""), "/Books");
assert.equal(h.validDownloadDir(" /Books2 "), "/Books2");
assert.equal(h.validDownloadDir("/Books/Novels"), "/Books/Novels");
assert.equal(h.validDownloadDir("Books"), null);
assert.equal(h.validDownloadDir("/Books/../etc"), null);
assert.equal(h.validDownloadDir("/Books?x=1"), null);

// Series override: plain decimal numbers the Library app can parse, written as calibre tags
assert.equal(h.seriesNumberText("2"), "2");
assert.equal(h.seriesNumberText(" 2.5 "), "2.5");
assert.equal(h.seriesNumberText("+3"), "3");
assert.equal(h.seriesNumberText(".5"), ".5");
assert.equal(h.seriesNumberText(""), null);
assert.equal(h.seriesNumberText("1e3"), null);        // Library's parser takes plain decimals only
assert.equal(h.seriesNumberText("2,5"), null);
assert.equal(h.seriesNumberText("abc"), null);
assert.equal(h.seriesNumberText("1000000"), "1000000");
assert.equal(h.seriesNumberText("1000001"), null);
assert.equal(h.seriesMetaTags("", "2"), "");
assert.equal(h.seriesMetaTags("A & B", "2.5"),
  '<meta name="calibre:series" content="A &amp; B"/><meta name="calibre:series_index" content="2.5"/>');
assert.equal(h.seriesMetaTags("A & B", ""), '<meta name="calibre:series" content="A &amp; B"/>');
assert.equal(h.seriesMetaTags("A", "x"), '<meta name="calibre:series" content="A"/>');

// Chapter ranges are chapter numbers, not positions
const ch = (n) => ({ id: String(n), title: "Chapter " + n + ": x" });
const list = [1, 2, 4, 719, 720, 920, 921, 922, 950, 983].map(ch);
assert.deepEqual(h.chaptersInRange(list, { from: 921 }).map((c) => c.id), ["921", "922", "950", "983"]);
assert.deepEqual(h.chaptersInRange(list, { from: 719, to: 721 }).map((c) => c.id), ["719", "720"]);
assert.deepEqual(h.chaptersInRange(list, null).map((c) => c.id), list.map((c) => c.id));
assert.deepEqual(h.chaptersInRange(list, { from: 5000 }).map((c) => c.id), []);
// titles without a number go by position
const unnumbered = [{ id: "a", title: "Prologue" }, { id: "b", title: "One" }, { id: "c", title: "Two" }];
assert.deepEqual(h.chaptersInRange(unnumbered, { from: 2 }).map((c) => c.id), ["b", "c"]);

// An update stops at the first known post only when the book covers its range
const haveRange = new Map(list.filter((c) => +c.id >= 921).map((c) => [c.id, c]));
assert.equal(h.updateCanStop(haveRange, { from: 921 }), true);                 // covers the lower bound
assert.equal(h.updateCanStop(haveRange, { from: 800 }), false);                // lowered: backfill older chapters
const contiguous = new Map();
for (let n = 921; n <= 950; n++) contiguous.set(String(n), ch(n));
assert.equal(h.updateCanStop(contiguous, { from: 921, to: 950 }), true);       // covers both ends
assert.equal(h.updateCanStop(haveRange, { from: 921, to: 990 }), false);       // top not reached yet
const holey = new Map(contiguous);
holey.delete("940");
assert.equal(h.updateCanStop(holey, { from: 921, to: 950 }), false);           // hole below the tail
assert.equal(h.updateCanStop(new Map([["x", { id: "x", title: "Prologue" }]]), { from: 1 }), false); // unnumbered: no safe stop
assert.equal(h.updateCanStop(haveRange, null), true);                          // no range: the old fast path
assert.equal(h.updateCanStop(new Map(list.map((c) => [c.id, c])), { from: 5000 }), true); // book already passes that point

// The book's order keeps chapters the author no longer lists where they were
const have = new Map(list.map((c) => [c.id, c]));
const site = [1, 2, 4, 719, 920, 950].map(ch);      // 720, 921, 922, 983 are gone from the site
assert.deepEqual(h.bookOrder(site, have).map((c) => c.id), ["1", "2", "4", "719", "720", "920", "921", "922", "950", "983"]);
const leading = new Map([["x", { id: "x", title: "Prologue" }], ["y", { id: "y", title: "Chapter 1" }], ["z", { id: "z", title: "Chapter 2" }]]);
assert.deepEqual(h.bookOrder([{ id: "y", title: "Chapter 1" }], leading).map((c) => c.id), ["x", "y", "z"]);

console.log("plugin helpers OK");

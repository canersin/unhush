CREATE TABLE IF NOT EXISTS results (
  id INTEGER PRIMARY KEY, day TEXT, country TEXT, asn INTEGER, provider TEXT, app TEXT, engine TEXT, os TEXT,
  result TEXT, method TEXT, deep INTEGER, tried TEXT, dns INTEGER, ports TEXT, other_programs TEXT, log TEXT,
  system TEXT, before TEXT, seconds INTEGER
);
CREATE INDEX IF NOT EXISTS by_provider ON results (asn, day);
CREATE TABLE IF NOT EXISTS problems (
  id INTEGER PRIMARY KEY, day TEXT, country TEXT, asn INTEGER, provider TEXT, app TEXT, os TEXT, site TEXT, kind TEXT
);
CREATE INDEX IF NOT EXISTS by_site ON problems (site, day);
CREATE TABLE IF NOT EXISTS submissions (
  id INTEGER PRIMARY KEY, day TEXT, from_country TEXT, asn INTEGER, provider TEXT,
  name TEXT, about TEXT, country TEXT, sites TEXT, maker TEXT, email TEXT, logo TEXT, state TEXT NOT NULL DEFAULT 'new'
);
CREATE INDEX IF NOT EXISTS by_state ON submissions (state);
CREATE TABLE IF NOT EXISTS votes (id INTEGER PRIMARY KEY, day TEXT, country TEXT, asn INTEGER, list TEXT, good INTEGER);
CREATE INDEX IF NOT EXISTS by_list ON votes (list, day);
-- Changes made to lists.json on the admin page, and the lists added there
CREATE TABLE IF NOT EXISTS official (id TEXT PRIMARY KEY, data TEXT NOT NULL, logo TEXT NOT NULL DEFAULT '', hidden INTEGER NOT NULL DEFAULT 0);

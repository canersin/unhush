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

#!/bin/sh
# Which sites people reported in the last 90 days, most providers first. Add the good ones to lists.json, run test.mjs, then deploy.
cd "$(dirname "$0")" && exec "${WRANGLER:-wrangler}" d1 execute unhush-share --remote --command "
SELECT site, kind, country, count(DISTINCT asn) AS providers, count(*) AS reports, max(day) AS last
FROM problems WHERE day >= date('now', '-90 days') GROUP BY site, kind, country ORDER BY providers DESC, reports DESC LIMIT 50"

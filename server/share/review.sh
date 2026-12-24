#!/bin/sh
# What people sent. Nothing appears on the site until it is approved here.
#   review.sh              submissions waiting, and the sites reported most in 90 days
#   review.sh ok NUMBER    publish a submission      review.sh no NUMBER    refuse it, or take it down again
cd "$(dirname "$0")" || exit 1
sql() { "${WRANGLER:-wrangler}" d1 execute unhush-share "${WHERE:---remote}" --command "$1"; }
case "$1 $2" in
" ")
    sql "SELECT id, day, from_country AS sender, name, about, mode, country, sites FROM submissions WHERE state = 'new' ORDER BY id LIMIT 30"
    sql "SELECT site, kind, country, count(DISTINCT asn) AS providers, count(*) AS reports, max(day) AS last FROM problems WHERE day >= date('now', '-90 days') GROUP BY site, kind, country ORDER BY providers DESC, reports DESC LIMIT 50" ;;
"ok "*[!0-9]* | "no "*[!0-9]* | "ok " | "no ") echo "a number is needed" >&2; exit 1 ;;
"ok "* | "no "*) sql "UPDATE submissions SET state = '$1' WHERE id = $2" ;;
*) sed -n 2,4p "$0" >&2; exit 1 ;;
esac

#!/bin/sh
# What people sent. Nothing appears on the site until it is approved here.
#   review.sh              submissions waiting, and the sites reported most in 90 days
#   review.sh logo NUMBER  open the picture of a submission
#   review.sh ok NUMBER    publish a submission
#   review.sh no NUMBER    refuse it, or take it down again; the sender's e-mail and picture are erased
cd "$(dirname "$0")" || exit 1
sql() { "${WRANGLER:-wrangler}" d1 execute unhush-share "${WHERE:---remote}" "$@"; }
case "$2" in *[!0-9]*) echo "a number is needed" >&2; exit 1 ;; esac
case "$1:${2:+n}" in
:)
    sql --command "SELECT id, day, from_country AS sender, maker, email, name, about, country, sites, logo <> '' AS picture FROM submissions WHERE state = 'new' ORDER BY id LIMIT 30"
    sql --command "SELECT site, kind, country, count(DISTINCT asn) AS providers, count(*) AS reports, max(day) AS last FROM problems WHERE day >= date('now', '-90 days') GROUP BY site, kind, country ORDER BY providers DESC, reports DESC LIMIT 50" ;;
logo:n)
    file=$(mktemp --suffix .png) || exit 1
    sql --json --command "SELECT logo FROM submissions WHERE id = $2" | sed -n 's/.*"logo": "\([A-Za-z0-9+/=]*\)".*/\1/p' | base64 -d >"$file"
    [ -s "$file" ] || { echo "no picture" >&2; exit 1; }
    echo "$file"; xdg-open "$file" >/dev/null 2>&1 ;;
ok:n) sql --command "UPDATE submissions SET state = 'ok' WHERE id = $2" ;;
no:n) sql --command "UPDATE submissions SET state = 'no', email = '', logo = '' WHERE id = $2" ;;
*) sed -n 2,6p "$0" >&2; exit 1 ;;
esac

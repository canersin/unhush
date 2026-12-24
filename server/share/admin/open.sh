#!/bin/sh
# Opens the admin page on this computer only, working on the real site. Needs a wrangler that is logged in. Ctrl+C closes it.
cd "$(dirname "$0")" || exit 1
exec "${WRANGLER:-wrangler}" dev --ip 127.0.0.1 --port "${PORT:-8790}" --var LOCAL:yes "$@"

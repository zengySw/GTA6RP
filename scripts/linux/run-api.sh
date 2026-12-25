#!/usr/bin/env bash
# Run the API backend from the workspace with the local `.env` settings.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

if [[ -f .env ]]; then
    # Read KEY=VALUE lines without evaluating shell syntax in values.
    while IFS= read -r line || [[ -n "$line" ]]; do
        line="${line%$'\r'}"
        [[ -z "$line" || "$line" == \#* ]] && continue
        key="${line%%=*}"
        value="${line#*=}"
        [[ "$key" =~ ^[A-Za-z_][A-Za-z0-9_]*$ ]] || continue
        if [[ "$value" == \"*\" && "$value" == *\" && ${#value} -ge 2 ]]; then
            value="${value:1:${#value}-2}"
        elif [[ "$value" == \'*\' && "$value" == *\' && ${#value} -ge 2 ]]; then
            value="${value:1:${#value}-2}"
        fi
        export "$key=$value"
    done < .env
fi

# Start the user-local development PostgreSQL when it is installed and stopped.
pg_bin="${GTA6RP_PG_BIN:-$HOME/.local/share/gta6rp-dev/pg/bin}"
pg_data="${GTA6RP_PGDATA:-$HOME/.local/share/gta6rp-dev/data}"
if [[ -x "$pg_bin/pg_ctl" && -f "$pg_data/PG_VERSION" ]]; then
    pg_base="$(dirname "$pg_data")"
    mkdir -p "$pg_base/run"
    if ! "$pg_bin/pg_ctl" -D "$pg_data" status >/dev/null 2>&1; then
        "$pg_bin/pg_ctl" -D "$pg_data" -l "$pg_base/postgres.log" -w start >/dev/null
    fi
fi

exec cargo run --locked -p gta6rp-api -- "$@"

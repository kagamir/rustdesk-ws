#!/usr/bin/env bash
# Use disposable keys, CA and application settings. Nothing is installed in the OS trust store.
set -euo pipefail
cd "$(dirname "$0")/.."
bin=$(cd "${1:-target/wss-server/target/release}" && pwd)
test -x "$bin/hbbs" && test -x "$bin/hbbr" || { echo "Missing hbbs or hbbr in $bin" >&2; exit 1; }
command -v caddy >/dev/null
test_bin=$(cargo test --locked -p base --test private_wss --no-run --message-format=json-render-diagnostics |
    python3 -c 'import json,sys; print(next(o["executable"] for o in map(json.loads,sys.stdin) if o.get("executable") and o["target"]["name"] == "private_wss"))')
tmp=$(mktemp -d)
pids=()
cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    wait || true
    rm -rf "$tmp"
}
trap cleanup EXIT
export XDG_CONFIG_HOME="$tmp/config" XDG_DATA_HOME="$tmp/data"
export RUSTDESK_DOMAIN=localhost:34443 HBBS_WS=127.0.0.1:31118 HBBR_WS=127.0.0.1:31119
{
    printf '{\n admin off\n skip_install_trust\n auto_https disable_redirects\n}\n'
    sed '/^https:/a\    bind 127.0.0.1' wss/Caddyfile
} > "$tmp/Caddyfile"
cd "$tmp"
TEST_HBBS=no "$bin/hbbs" -b 127.0.0.1 -p 31116 -k _ >hbbs.log 2>&1 &
pids+=("$!")
for _ in {1..100}; do [[ -s id_ed25519.pub ]] && break; sleep 0.1; done
TEST_HBBS_KEY=$(cat id_ed25519.pub)
export TEST_HBBS_KEY
"$bin/hbbr" -b 127.0.0.1 -p 31117 -k _ >hbbr.log 2>&1 &
pids+=("$!")
caddy run --config Caddyfile >caddy.log 2>&1 &
pids+=("$!")
ca="$XDG_DATA_HOME/caddy/pki/authorities/local/root.crt"
for _ in {1..100}; do
    if [[ -s $ca ]] && curl --noproxy '*' -s --cacert "$ca" "https://$RUSTDESK_DOMAIN/" >/dev/null; then break; fi
    sleep 0.1
done
for pid in "${pids[@]}"; do kill -0 "$pid"; done
curl --noproxy '*' -sS --cacert "$ca" "https://$RUSTDESK_DOMAIN/" >/dev/null
"$test_bin" --ignored --exact untrusted_certificate
SSL_CERT_FILE="$ca" "$test_bin" --ignored --exact private_session

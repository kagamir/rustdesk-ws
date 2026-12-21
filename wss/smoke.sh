#!/usr/bin/env bash
# Use disposable keys, CA and application settings. Nothing is installed in the OS trust store.
set -euo pipefail
cd "$(dirname "$0")/.."
bin=$(cd "${1:-target/wss-server/target/release}" && pwd)
test -x "$bin/hbbs" && test -x "$bin/hbbr" || { echo "Missing hbbs or hbbr in $bin" >&2; exit 1; }
command -v caddy >/dev/null
bash wss/prepare-client.sh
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
# Match the literal Caddy placeholder before Caddy expands its environment.
# shellcheck disable=SC2016
sed -e 's/{$RUSTDESK_DOMAIN}/localhost:34444/' \
    -e '/^https:/a\    tls leaf.crt leaf.key' "$tmp/Caddyfile" > "$tmp/self.Caddyfile"
cd "$tmp"
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj /CN=localhost \
    -addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE \
    -keyout leaf.key -out leaf.crt 2>openssl.log
caddy run --adapter caddyfile --config self.Caddyfile >self.log 2>&1 &
pids+=("$!")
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
openssl s_client -connect 127.0.0.1:34443 -servername localhost </dev/null 2>/dev/null |
    openssl x509 -out trusted.crt
export SSL_CERT_FILE="$ca"
for cert in trusted.crt leaf.crt; do
    port=34443
    if [[ $cert == leaf.crt ]]; then port=34444; fi
    pin=$(openssl x509 -in "$cert" -noout -fingerprint -sha256)
    TEST_WSS_PIN="${pin#*=}" TEST_WSS_PORT="$port" "$test_bin" --ignored --exact pinned_certificate
done
"$test_bin" --ignored --exact private_session

#!/usr/bin/env bash
# Check that `fetch` refuses bad certificates. Usage: tls-test.sh <fetch program> [wine]
# Run it once as it is (nothing here is trusted), then as root in a private mount namespace, where
# the test CA is trusted for this script only:  unshare -m env TRUST=1 tls-test.sh ...
set -euo pipefail

fetch=$(realpath "$1")
run=("${@:2}" "$fetch")
dir=$(mktemp -d)
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$dir"' EXIT
cd "$dir"
today=$(date -d yesterday +%y%m%d000000Z) later=$(date -d '+20 days' +%y%m%d000000Z)

openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 30 -subj "/CN=Spike Test CA" \
    -addext "keyUsage=critical,keyCertSign,cRLSign" 2>/dev/null
mkdir certs; : > index.txt; echo 01 > serial
printf '%s\n' '[ca]' 'default_ca=d' '[d]' 'database=index.txt' 'new_certs_dir=certs' 'serial=serial' \
    'default_md=sha256' 'policy=p' 'copy_extensions=copy' 'unique_subject=no' '[p]' 'commonName=supplied' > ca.cnf
issue() { # name, host, start, end
    openssl req -newkey rsa:2048 -nodes -keyout "$1.key" -out "$1.csr" -subj "/CN=$2" \
        -addext "subjectAltName=DNS:$2" -addext "extendedKeyUsage=serverAuth" 2>/dev/null
    openssl ca -batch -config ca.cnf -cert ca.pem -keyfile ca.key -in "$1.csr" -out "$1.pem" \
        -startdate "$3" -enddate "$4" -notext 2>/dev/null
}
issue good localhost "$today" "$later"
issue wrong-name other.test "$today" "$later"
issue expired localhost 250101000000Z 250201000000Z
openssl req -x509 -newkey rsa:2048 -nodes -keyout self-signed.key -out self-signed.pem -days 30 \
    -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost" 2>/dev/null

if [[ -n ${TRUST:-} ]]; then
    store=/etc/ssl/certs/ca-certificates.crt
    cat "$store" ca.pem > store.pem
    mount --bind store.pem "$store"
fi

cat > server.py <<'P'
import http.server, ssl, threading
class Hello(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/to-http":
            self.send_response(302); self.send_header("Location", "http://localhost:9450/"); self.end_headers(); return
        self.send_response(200); self.send_header("Content-Length", "5"); self.end_headers(); self.wfile.write(b"hello")
    def log_message(self, *args): pass
def serve(port, name=None):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Hello)
    if name:
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(name + ".pem", name + ".key")
        server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever).start()
serve(9450)
for i, name in enumerate(["good", "wrong-name", "expired", "self-signed"]): serve(9443 + i, name)
P
python3 -I server.py &
sleep 1

hash=$(printf hello | sha256sum | cut -d' ' -f1)
for test in good:9443/ wrong-name:9444/ expired:9445/ self-signed:9446/ to-http:9443/to-http; do
    printf '%-12s %s\n' "${test%%:*}" "$("${run[@]}" "https://localhost:${test#*:}" file "$hash" 2>&1 | tail -1)"
done

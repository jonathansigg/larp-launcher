#!/usr/bin/env bash
# Check that `fetch` refuses bad certificates. Usage: tls-test.sh <fetch program> [wine]
# Run it once as it is (nothing here is trusted), then as root in a private mount namespace, where
# the test CA is trusted for this script only:  unshare -m env TRUST=1 tls-test.sh ...
# On Windows (Git Bash) TRUST=1 adds the test CA to the machine's store and takes it out again, so
# it runs only on a CI machine there. Exit code 1 if a certificate is not treated as it should be.
set -euo pipefail

fetch=$(realpath "$1")
run=("${@:2}" "$fetch")
dir=$(mktemp -d)
windows=; [[ $(uname -s) == MINGW* ]] && windows=1
finish() {
    kill $(jobs -p) 2>/dev/null || true
    if [[ -n $windows && -n ${TRUST:-} ]]; then certutil.exe -delstore Root "Spike Test CA" >/dev/null || true; fi
    wait 2>/dev/null || true
    cd / && { rm -rf "$dir" || echo "left behind: $dir (still in use)"; }
}
trap finish EXIT
cd "$dir"
if [[ -n $windows ]]; then
    export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' # keep "/CN=..." as it is
    if [[ -n ${TRUST:-} && ${CI:-} != true ]]; then echo "TRUST=1 is for CI machines only" >&2; exit 2; fi
fi
ssl() { openssl "$@" 2>>openssl.log || { cat openssl.log >&2; exit 1; }; }
today=$(date -d yesterday +%y%m%d000000Z) later=$(date -d '+20 days' +%y%m%d000000Z)

printf '%s\n' '[req]' 'distinguished_name=dn' '[dn]' > req.cnf
ssl req -config req.cnf -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 30 -subj "/CN=Spike Test CA" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign"
mkdir certs; : > index.txt; echo 01 > serial
printf '%s\n' '[ca]' 'default_ca=d' '[d]' 'database=index.txt' 'new_certs_dir=certs' 'serial=serial' \
    'default_md=sha256' 'policy=p' 'copy_extensions=copy' 'unique_subject=no' '[p]' 'commonName=supplied' > ca.cnf
issue() { # name, host, start, end
    ssl req -config req.cnf -newkey rsa:2048 -nodes -keyout "$1.key" -out "$1.csr" -subj "/CN=$2" \
        -addext "subjectAltName=DNS:$2" -addext "extendedKeyUsage=serverAuth"
    ssl ca -batch -config ca.cnf -cert ca.pem -keyfile ca.key -in "$1.csr" -out "$1.pem" \
        -startdate "$3" -enddate "$4" -notext
}
issue good localhost "$today" "$later"
issue wrong-name other.test "$today" "$later"
issue expired localhost 250101000000Z 250201000000Z
ssl req -config req.cnf -x509 -newkey rsa:2048 -nodes -keyout self-signed.key -out self-signed.pem -days 30 \
    -subj "/CN=localhost" -addext "subjectAltName=DNS:localhost"

if [[ -n ${TRUST:-} && -n $windows ]]; then
    certutil.exe -f -addstore Root ca.pem >/dev/null
elif [[ -n ${TRUST:-} ]]; then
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
"$(command -v python3 || command -v python)" -I server.py &
for _ in {1..40}; do (: </dev/tcp/127.0.0.1/9446) 2>/dev/null && break; sleep 0.5; done

# libcurl, WinHTTP under Wine, WinHTTP on Windows; for the redirect also the 302 itself is a refusal
bad_certificate='libcurl error 60:|error 12157 |error 12175 '
bad_redirect='libcurl error 1:|error 12156 |HTTP status 302'
hash=$(printf hello | sha256sum | cut -d' ' -f1)
failed=0
for test in good:9443/ wrong-name:9444/ expired:9445/ self-signed:9446/ to-http:9443/to-http; do
    name=${test%%:*} want=$bad_certificate
    if [[ -n ${TRUST:-} && $name == good ]]; then want='^ok: '; fi
    if [[ -n ${TRUST:-} && $name == to-http ]]; then want=$bad_redirect; fi
    rm -f file
    got=$("${run[@]}" "https://localhost:${test#*:}" file "$hash" 2>&1 | tail -1 | tr -d '\r') || true
    verdict=as-expected
    if [[ ! $got =~ $want || ( $want != '^ok: ' && -e file ) ]]; then verdict=WRONG failed=1; fi
    printf '%-12s %-12s %s\n' "$name" "$verdict" "$got"
done
exit $failed

#!/usr/bin/env bash
# Makes the certificate of the ClickHouse development servers, for the name
# localhost, and the authority that signs it, into servers/tls/ (mounted on
# /tls), which Git ignores: no key goes into the repository. The key of the
# authority is not kept. Run by the service clickhouse-certificate of
# compose.yaml; does nothing once the certificate is there.

set -euo pipefail

cd /tls
if [ -f server.pem ]; then
    exit 0
fi
work=$(mktemp --directory)
openssl ecparam -name prime256v1 -genkey -noout -out "$work/authority.key"
openssl req -x509 -new -key "$work/authority.key" -sha256 -days 3650 \
    -subj "/CN=Prisme development authority" -out authority.pem
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes \
    -keyout server.key -subj "/CN=localhost" -out "$work/server.csr"
printf 'subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' \
    > "$work/extensions"
openssl x509 -req -in "$work/server.csr" -CA authority.pem -CAkey "$work/authority.key" \
    -CAcreateserial -CAserial "$work/serial" -days 3650 -sha256 \
    -extfile "$work/extensions" -out "$work/server.pem"
# The account of the server is not the one that runs this script.
chmod 644 authority.pem server.key
# Last: its presence tells that the others are whole.
install --mode=644 "$work/server.pem" server.pem

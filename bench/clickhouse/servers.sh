#!/usr/bin/env bash
# Gives the containers of the version research of ClickHouse what the measure
# `connections` of bench/clickhouse needs: TLS on the ports 8443 and 9440, with
# a certificate for the name localhost alone (not 127.0.0.1), signed by an
# authority written into target/clickhouse-measures/tls/.
#
# The containers are started first; they restart, side by side. From the root
# of the repository: bash bench/clickhouse/servers.sh

set -euo pipefail

# Git Bash on Windows would rewrite the paths of the containers, and the
# subjects of the certificates, into paths of Windows.
export MSYS_NO_PATHCONV=1

containers=$(docker ps --filter name=^prisme-probe-clickhouse- --format '{{.Names}}')
folder=target/clickhouse-measures/tls

mkdir -p "$folder"
if [ ! -f "$folder/server.pem" ]; then
    (
        cd "$folder"
        openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 3650 -subj "/CN=Prisme measures authority" 2>/dev/null
        openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj "/CN=localhost" 2>/dev/null
        printf 'subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n' > server.ext
        openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.pem -days 3650 -extfile server.ext 2>/dev/null
    )
fi
cat > "$folder/measures.xml" <<'XML'
<clickhouse>
    <https_port>8443</https_port>
    <tcp_port_secure>9440</tcp_port_secure>
    <openSSL>
        <server>
            <certificateFile>/etc/clickhouse-server/measures-server.pem</certificateFile>
            <privateKeyFile>/etc/clickhouse-server/measures-server.key</privateKeyFile>
            <verificationMode>none</verificationMode>
        </server>
    </openSSL>
</clickhouse>
XML

for container in $containers; do
    (
        docker cp "$folder/server.pem" "$container:/etc/clickhouse-server/measures-server.pem"
        docker cp "$folder/server.key" "$container:/etc/clickhouse-server/measures-server.key"
        docker cp "$folder/measures.xml" "$container:/etc/clickhouse-server/config.d/measures.xml"
        docker exec --user root "$container" sh -c 'cd /etc/clickhouse-server && chown clickhouse:clickhouse measures-server.* config.d/measures.xml && chmod 600 measures-server.key'
        docker restart "$container"
    ) > /dev/null 2>&1 &
done
wait
echo "TLS on: $containers"

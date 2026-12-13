#!/usr/bin/env bash
# Gives the containers of the version research of PostgreSQL what the measure
# `connections` of bench/postgresql needs: a certificate of authority and
# a certificate of the server for localhost and 127.0.0.1 (written into
# target/postgresql-measures/tls/, the authority read by the measure), TLS on,
# and accounts that authenticate each their own way, the account postgres
# keeping `trust`:
#
#   measures_scram     scram-sha-256, password `scram`, with or without TLS
#   measures_md5       md5, password `md5`
#   measures_password  password in clear, password `password`
#   measures_tls       scram-sha-256 over TLS only, password `tls`
#   measures_ghost     scram-sha-256, an account that does not exist
#
# Run again, it writes the same rules again in place of its own.
#
# The containers are started first. From the root of the repository:
#   bash bench/postgresql/servers.sh

set -euo pipefail

# Git Bash on Windows would rewrite the paths of the containers (/var/lib/...)
# into paths of Windows.
export MSYS_NO_PATHCONV=1

containers="prisme-probe-postgresql-12.22 prisme-probe-postgresql-13.23 prisme-probe-postgresql-14.25 prisme-probe-postgresql-15.20 prisme-probe-postgresql-18.7 prisme-probe-postgresql-19.0"
folder=target/postgresql-measures/tls
first=${containers%% *}

mkdir -p "$folder"
if [ ! -f "$folder/server.key" ]; then
    docker exec "$first" sh -c '
        set -e
        rm -rf /tmp/measures-tls && mkdir /tmp/measures-tls && cd /tmp/measures-tls
        openssl req -x509 -newkey rsa:2048 -nodes -keyout ca.key -out ca.pem -days 3650 -subj "/CN=Prisme measures authority" 2>/dev/null
        openssl req -newkey rsa:2048 -nodes -keyout server.key -out server.csr -subj "/CN=localhost" 2>/dev/null
        printf "subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n" > server.ext
        openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.pem -days 3650 -extfile server.ext 2>/dev/null'
    for file in ca.pem server.pem server.key; do
        docker cp "$first:/tmp/measures-tls/$file" "$folder/$file"
    done
fi

for container in $containers; do
    docker exec "$container" mkdir -p /var/lib/postgresql/measures-tls
    docker cp "$folder/server.pem" "$container:/var/lib/postgresql/measures-tls/server.pem"
    docker cp "$folder/server.key" "$container:/var/lib/postgresql/measures-tls/server.key"
    docker exec "$container" sh -c 'chown -R postgres:postgres /var/lib/postgresql/measures-tls && chmod 600 /var/lib/postgresql/measures-tls/server.key'
    docker exec "$container" psql -U postgres -q -c "ALTER SYSTEM SET ssl = on" \
        -c "ALTER SYSTEM SET ssl_cert_file = '/var/lib/postgresql/measures-tls/server.pem'" \
        -c "ALTER SYSTEM SET ssl_key_file = '/var/lib/postgresql/measures-tls/server.key'"
    docker exec -i "$container" psql -U postgres -q -v ON_ERROR_STOP=1 <<'SQL'
SET client_min_messages = error;
SET password_encryption = 'scram-sha-256';
DROP ROLE IF EXISTS measures_scram, measures_md5, measures_password, measures_tls;
CREATE ROLE measures_scram LOGIN PASSWORD 'scram';
CREATE ROLE measures_password LOGIN PASSWORD 'password';
CREATE ROLE measures_tls LOGIN PASSWORD 'tls';
SET password_encryption = 'md5';
CREATE ROLE measures_md5 LOGIN PASSWORD 'md5';
SQL
    hba=$(docker exec "$container" psql -U postgres -At -c "SHOW hba_file")
    docker exec "$container" sh -c "
        printf '%s\n' \
            'hostssl all measures_tls all scram-sha-256' \
            'host all measures_tls all reject' \
            'host all measures_scram all scram-sha-256' \
            'host all measures_md5 all md5' \
            'host all measures_password all password' \
            'host all measures_ghost all scram-sha-256' > /tmp/hba
        grep -v measures_ '$hba' >> /tmp/hba && cat /tmp/hba > '$hba'"
    docker exec "$container" psql -U postgres -q -At -c "SELECT pg_reload_conf()" > /dev/null
    echo "$container: $(docker exec "$container" psql -U postgres -At -c "SHOW ssl")"
done

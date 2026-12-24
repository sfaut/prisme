-- TLS of the connections to a server (docs/roadmaps/POSTGRESQL.md,
-- decision 11), for every engine of the family 'server'.

-- How the connections use TLS (TlsMode, crates/connectors/src/tls.rs):
-- 'disable' never; 'prefer' when the server offers it, without checking
-- its certificate (default, and for the connections saved before);
-- 'require' always, without checking it; 'verify_ca' always, the
-- certificate signed by a known authority; 'verify_full' the same, and
-- given to the name of the host.
ALTER TABLE connection_servers
    ADD COLUMN tls_mode TEXT NOT NULL DEFAULT 'prefer'
        CHECK (tls_mode IN ('disable', 'prefer', 'require', 'verify_ca', 'verify_full'));

-- Certificates of the authorities that check the server, as PEM text, in
-- place of the authorities known to Prisme; empty string: those. Only read
-- by the modes that check the server ('verify_ca', 'verify_full').
ALTER TABLE connection_servers
    ADD COLUMN tls_authority TEXT NOT NULL DEFAULT '' CHECK (length(tls_authority) <= 65536);

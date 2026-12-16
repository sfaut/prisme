WITH ds (id, grand, prix, taux, réel, "créé le", horodatage, jour, heure, durée, "select", vide, json, octets, drapeau, bits, oui, ident, entiers, textes, plage, adresse) AS (
    VALUES
        ('1'::integer, '9007199254740993'::bigint, '12.50'::numeric(10,2), '0.125'::double precision, '1.5'::real, '2026-10-12 09:32:00+00'::timestamp with time zone, '2026-10-12 09:32:00'::timestamp without time zone, '2026-10-12'::date, '12:00:00'::time without time zone, '1 day 02:03:04'::interval, 'dit ''oui'''::text, ''::character varying(20), '{"a": "x\ny"}'::jsonb, '\xff001a'::bytea, '101'::bit(3), '0011'::bit varying(8), 't'::boolean, 'a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11'::uuid, '{1,2,NULL}'::integer[], '{"a b",NULL,"c\"d"}'::text[], '[1,10)'::int4range, '192.168.0.7/24'::inet),
        ('-2'::integer, '-1'::bigint, '-3.00'::numeric(10,2), '0.0000001'::double precision, 'NaN'::real, NULL::timestamp with time zone, '2026-12-31 23:59:59.999999'::timestamp without time zone, '2026-01-01'::date, '23:59:59.999'::time without time zone, '-00:00:01'::interval, 'a\b \n'::text, NULL::character varying(20), '[1, 2]'::jsonb, '\x616263'::bytea, '000'::bit(3), ''::bit varying(8), 'f'::boolean, NULL::uuid, '{}'::integer[], '{}'::text[], 'empty'::int4range, '::1'::inet),
        ('3'::integer, NULL::bigint, NULL::numeric(10,2), 'Infinity'::double precision, NULL::real, '2026-02-03 04:05:06.5+00'::timestamp with time zone, NULL::timestamp without time zone, NULL::date, NULL::time without time zone, NULL::interval, 'ligne 1
ligne 2	tab € 😀'::text, ' espace '::character varying(20), NULL::jsonb, '\x'::bytea, NULL::bit(3), NULL::bit varying(8), NULL::boolean, NULL::uuid, NULL::integer[], NULL::text[], NULL::int4range, NULL::inet)
)
SELECT ALL id, grand, prix, taux, réel, "créé le", horodatage, jour, heure, durée, "select", vide, json, octets, drapeau, bits, oui, ident, entiers, textes, plage, adresse
FROM ds
;

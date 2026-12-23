WITH ds (id, grand, prix, taux, "réel", "créé le", horodatage, jour, "select", code, mot, oui, ident, adresse, "état", entiers, textes, "durée") AS (
    SELECT * FROM VALUES (
        ('18446744073709551615'::UInt64, '-57896044618658097711785492504343953926634992332820282019728792003956564819968'::Int256, '-1.5'::Decimal(38, 10), '0.0000001'::Nullable(Float64), '0.1'::Float32, '2026-10-12 09:32:00'::DateTime, '2026-10-12 09:32:00.123456'::DateTime64(6, 'Europe/Paris'), '1950-01-02'::Nullable(Date32), 'dit ''oui'''::String, 'ab'::FixedString(2), 'x'::LowCardinality(Nullable(String)), 'true'::Bool, 'a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a11'::UUID, '::1'::IPv6, 'a'::Enum8('a' = 1, 'b\'c' = 2), '[1,NULL,-3]'::Array(Nullable(Int32)), '[''a'',''it\\''s'']'::Array(String), '3'::IntervalDay),
        ('0'::UInt64, '1'::Int256, '12345678901234567.89'::Decimal(38, 10), 'inf'::Nullable(Float64), 'nan'::Float32, '1970-01-01 00:00:00'::DateTime, '1970-01-02 00:00:00.000000'::DateTime64(6, 'Europe/Paris'), NULL::Nullable(Date32), 'a\\b \\n'::String, 'cd'::FixedString(2), ''::LowCardinality(Nullable(String)), 'false'::Bool, '00000000-0000-0000-0000-000000000000'::UUID, '2001:db8::1'::IPv6, 'b''c'::Enum8('a' = 1, 'b\'c' = 2), '[]'::Array(Nullable(Int32)), '[]'::Array(String), '-1'::IntervalDay),
        ('1'::UInt64, '-1'::Int256, '0'::Decimal(38, 10), NULL::Nullable(Float64), '-inf'::Float32, '2100-01-01 00:00:00'::DateTime, '2100-01-01 00:00:00.500000'::DateTime64(6, 'Europe/Paris'), '2299-12-31'::Nullable(Date32), 'ligne 1
ligne 2	ab € 😀'::String, 'é'::FixedString(2), NULL::LowCardinality(Nullable(String)), 'true'::Bool, '00000000-0000-0000-0000-000000000001'::UUID, '::'::IPv6, 'a'::Enum8('a' = 1, 'b\'c' = 2), '[2]'::Array(Nullable(Int32)), '[''é'']'::Array(String), '0'::IntervalDay)
    )
)
SELECT ALL id, grand, prix, taux, "réel", "créé le", horodatage, jour, "select", code, mot, oui, ident, adresse, "état", entiers, textes, "durée"
FROM ds
;

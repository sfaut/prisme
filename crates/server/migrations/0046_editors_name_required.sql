-- An editor always has a name: the one given by its user, the name of its
-- connection when the user gave none, "Nouvel éditeur" when it has no
-- connection either. This migration names the editors that have none; the
-- next one forbids an empty name (the server normalizes every name it saves,
-- src/editors.rs).
UPDATE editors SET name = COALESCE(
    (SELECT connections.name FROM connections WHERE connections.id = editors.connection_id),
    'Nouvel éditeur'
)
WHERE trim(name, ' ' || char(9, 10, 11, 12, 13)) = '';

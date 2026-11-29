-- An editor always has a name: the one given by its user, the name of its
-- connection when the user gave none, "Nouvel éditeur" when it has no
-- connection either. The name is never empty nor made of blanks only
-- (space, tab, line feed, vertical tab, form feed, carriage return); the
-- server normalizes it on each write (src/editors.rs). The column was already
-- NOT NULL; the rule on blanks is held by triggers, as SQLite adds a CHECK
-- only by rebuilding the table.
UPDATE editors SET name = COALESCE(
    (SELECT connections.name FROM connections WHERE connections.id = editors.connection_id),
    'Nouvel éditeur'
)
WHERE trim(name, ' ' || char(9, 10, 11, 12, 13)) = '';

CREATE TRIGGER editors_name_not_blank_insert
BEFORE INSERT ON editors
WHEN trim(NEW.name, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'editors.name must not be empty nor made of blanks only');
END;

CREATE TRIGGER editors_name_not_blank_update
BEFORE UPDATE OF name ON editors
WHEN trim(NEW.name, ' ' || char(9, 10, 11, 12, 13)) = ''
BEGIN
    SELECT RAISE(ABORT, 'editors.name must not be empty nor made of blanks only');
END;

-- Kinds of statement (DROP TABLE, TRUNCATE TABLE...) that a user lets name an
-- object without its database: one row per guard switched off in the
-- preferences (see src/settings.rs). The guard refuses by default, so a user
-- without a row has every guard on. The kinds are those of QualifiedKind
-- (crates/dialects/src/qualified.rs).
CREATE TABLE user_unqualified_names (
    -- User whose preferences these are.
    user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- Kind of statement whose guard is off.
    kind TEXT NOT NULL CHECK (kind IN (
        'drop_table', 'drop_index', 'drop_view', 'drop_function',
        'drop_procedure', 'drop_event', 'truncate_table'
    )),
    PRIMARY KEY (user_id, kind)
) STRICT, WITHOUT ROWID;

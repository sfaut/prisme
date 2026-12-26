-- Preferences of the notebooks (docs/roadmaps/NOTEBOOK.md, decision 39). They
-- apply where nothing was set by hand.

-- Largest automatic height of the SQL of a cell, in lines.
ALTER TABLE users ADD COLUMN notebook_sql_lines INTEGER NOT NULL DEFAULT 10
    CHECK (notebook_sql_lines BETWEEN 4 AND 50);

-- Height of a result, in rows.
ALTER TABLE users ADD COLUMN notebook_result_rows INTEGER NOT NULL DEFAULT 8
    CHECK (notebook_result_rows BETWEEN 3 AND 50);

-- Width of the column of a new notebook, in percent of the room.
ALTER TABLE users ADD COLUMN notebook_width_percent INTEGER NOT NULL DEFAULT 100
    CHECK (notebook_width_percent BETWEEN 50 AND 100);

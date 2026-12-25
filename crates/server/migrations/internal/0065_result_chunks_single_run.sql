-- A result tab no longer refreshes (docs/ideas/QUESTIONS.md, section 3): its
-- rows are those of its single run, and the runs of its chunks go. The chunks
-- of the saved run of each tab are kept; those of a refresh that never ended,
-- Prisme stopped during it, are dropped.
--
-- tab_id: result tab whose saved result the chunk holds.
-- position: rank of the chunk in the result, from 0.
-- rows: rows of the chunk, in JSON: an array of rows, each one an array of
-- texts or nulls.
CREATE TABLE result_chunks_single (
    tab_id INTEGER NOT NULL REFERENCES result_tabs (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    rows TEXT NOT NULL,
    PRIMARY KEY (tab_id, position)
) STRICT;

INSERT INTO result_chunks_single (tab_id, position, rows)
SELECT result_chunks.tab_id, result_chunks.position, result_chunks.rows
FROM result_chunks
JOIN result_tabs ON result_tabs.id = result_chunks.tab_id AND result_tabs.run = result_chunks.run;

DROP TABLE result_chunks;

ALTER TABLE result_chunks_single RENAME TO result_chunks;

ALTER TABLE result_tabs DROP COLUMN run;

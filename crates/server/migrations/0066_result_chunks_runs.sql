-- A result tab refreshes again (docs/ideas/QUESTIONS.md, section 3): the chunks
-- of each tab carry their run again, as migration 0024 made them, and 0065
-- undid. The saved rows of each tab become those of its run 0.
--
-- result_tabs.run: run of the tab whose chunks make its saved result. A
-- refresh writes the chunks of the next run, which only replace them once it
-- succeeds.
-- run: run of the tab that wrote the chunk.
-- position: rank of the chunk in its run, from 0.
-- rows: rows of the chunk, in JSON: an array of rows, each one an array of
-- texts or nulls.
ALTER TABLE result_tabs ADD COLUMN run INTEGER NOT NULL DEFAULT 0;

CREATE TABLE result_chunks_runs (
    tab_id INTEGER NOT NULL REFERENCES result_tabs (id) ON DELETE CASCADE,
    run INTEGER NOT NULL,
    position INTEGER NOT NULL,
    rows TEXT NOT NULL,
    PRIMARY KEY (tab_id, run, position)
) STRICT;

INSERT INTO result_chunks_runs (tab_id, run, position, rows)
SELECT tab_id, 0, position, rows
FROM result_chunks;

DROP TABLE result_chunks;

ALTER TABLE result_chunks_runs RENAME TO result_chunks;

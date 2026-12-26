-- Notebooks: the second kind of document (docs/roadmaps/NOTEBOOK.md,
-- decision 1). Name, place in the library and tab are in documents.
CREATE TABLE notebooks (
    -- Document of the notebook.
    id INTEGER PRIMARY KEY REFERENCES documents (id) ON DELETE CASCADE ON UPDATE CASCADE
) STRICT;

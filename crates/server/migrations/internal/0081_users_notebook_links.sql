-- Links between the cells, in the list of the cells of a notebook
-- (docs/roadmaps/NOTEBOOK.md, decision 43).

-- Links drawn side by side; beyond, they share the last level.
ALTER TABLE users ADD COLUMN notebook_link_levels INTEGER NOT NULL DEFAULT 10
    CHECK (notebook_link_levels BETWEEN 1 AND 20);

-- Gap between two levels, in pixels.
ALTER TABLE users ADD COLUMN notebook_link_gap INTEGER NOT NULL DEFAULT 3
    CHECK (notebook_link_gap BETWEEN 2 AND 8);

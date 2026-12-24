-- Language of the interface, set in the preferences of the user
-- (src/settings.rs; docs/roadmaps/I18N.md, decision 3).

-- Language of the interface: its code (fr, en, es, de, it, or the code of a
-- language that a contributor added); empty string: the first language of the
-- browser that Prisme has, English otherwise (default). The interface checks
-- the code against its languages: the database holds the text only.
ALTER TABLE users ADD COLUMN language TEXT NOT NULL DEFAULT '' CHECK (length(language) <= 8);

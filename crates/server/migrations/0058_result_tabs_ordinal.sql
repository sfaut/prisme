-- Number shown in the label of each result tab ("Résultat No 3"): a batch
-- numbers its tabs from the largest number among the tabs still open, plus
-- 1 (src/editors.rs, `start_batch`). The tabs saved before take the number
-- of their query, from 1.
ALTER TABLE result_tabs ADD COLUMN ordinal INTEGER NOT NULL DEFAULT 0 CHECK (ordinal >= 0);
UPDATE result_tabs SET ordinal = query + 1;

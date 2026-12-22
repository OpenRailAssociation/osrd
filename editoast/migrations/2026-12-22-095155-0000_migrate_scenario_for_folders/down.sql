DELETE FROM scenario WHERE study_id IS NULL;

ALTER TABLE scenario RENAME COLUMN created_at TO creation_date;

ALTER TABLE scenario
    DROP COLUMN created_by,
    DROP COLUMN color,
    DROP COLUMN folder_id,
    ALTER COLUMN study_id SET NOT NULL;

DROP TYPE scenario_color;

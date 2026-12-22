CREATE TYPE scenario_color AS ENUM (
    'GREY',
    'YELLOW',
    'ORANGE',
    'RED',
    'BLUE',
    'PURPLE',
    'GREEN',
    'BROWN'
);

ALTER TABLE scenario
    ADD COLUMN folder_id int8 NULL REFERENCES scenario_folder(id) ON DELETE CASCADE,
    ADD COLUMN color scenario_color NOT NULL DEFAULT 'GREY',
    ADD COLUMN created_by int8 NULL REFERENCES authn_user(id) ON DELETE SET NULL,
    ALTER COLUMN study_id DROP NOT NULL;

ALTER TABLE scenario RENAME COLUMN creation_date TO created_at;

CREATE INDEX idx_scenario_folder_id ON scenario (folder_id);
CREATE INDEX idx_fkey_scenario_created_by ON scenario (created_by);

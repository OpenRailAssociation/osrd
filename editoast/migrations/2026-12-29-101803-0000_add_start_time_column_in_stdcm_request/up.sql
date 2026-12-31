ALTER TABLE stdcm_request ADD COLUMN start_time timestamptz NOT NULL DEFAULT NOW();

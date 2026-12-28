DROP TRIGGER trigger_check_train_schedule_timetable_type_unchanged ON train_schedule;
DROP FUNCTION check_train_schedule_timetable_type_unchanged();

CREATE OR REPLACE FUNCTION check_timetable_inheritance()
    RETURNS TRIGGER
    LANGUAGE plpgsql
AS $$
BEGIN
    IF EXISTS (
        SELECT 1
        FROM timetable
        WHERE id = NEW.outer_timetable_id
            AND is_train_schedule_set
    ) THEN
        RAISE EXCEPTION 'Invalid timetable_inheritance: a train schedule set cannot include a timetable';
    END IF;

    IF NOT EXISTS (
        SELECT 1
        FROM timetable AS outer_timetable, timetable AS inner_timetable
        WHERE outer_timetable.id = NEW.outer_timetable_id
            AND inner_timetable.id = NEW.inner_timetable_id
            AND inner_timetable.is_train_schedule_set
            AND inner_timetable.timetable_type = outer_timetable.timetable_type
            AND NEW.ranges IS NULL
    ) THEN
        RAISE EXCEPTION 'Invalid timetable_inheritance: only a train schedule set of the same type can be included and ranges must be NULL';
    END IF;

    RETURN NEW;
END;
$$;

-- Inclusions with ranges only exist between DAILY and HOURLY timetables
DELETE FROM timetable_inheritance WHERE ranges IS NOT NULL;
-- Cascades to their train schedules, inclusions and scenario links
DELETE FROM timetable WHERE timetable_type = 'DAILY';

-- Postgres cannot remove a value from an enum: recreate it without DAILY
DROP TRIGGER trigger_check_timetable_type_is_immutable ON timetable;
ALTER TYPE timetable_type RENAME TO timetable_type_old;
CREATE TYPE timetable_type AS ENUM (
    'CALENDAR',
    'HOURLY'
);
ALTER TABLE timetable ALTER COLUMN timetable_type DROP DEFAULT;
ALTER TABLE timetable
    ALTER COLUMN timetable_type TYPE timetable_type USING timetable_type::text::timetable_type;
ALTER TABLE timetable ALTER COLUMN timetable_type SET DEFAULT 'CALENDAR';
DROP TYPE timetable_type_old;
CREATE TRIGGER trigger_check_timetable_type_is_immutable
BEFORE UPDATE OF timetable_type ON timetable
FOR EACH ROW EXECUTE FUNCTION check_timetable_type_is_immutable();

ALTER TYPE timetable_type ADD VALUE 'DAILY';

-- Allowed inclusions:
-- - a timetable includes a train schedule set of the same type, without ranges
-- - a DAILY timetable includes an HOURLY timetable, with ranges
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
            AND (
                (
                    inner_timetable.is_train_schedule_set
                    AND inner_timetable.timetable_type = outer_timetable.timetable_type
                    AND NEW.ranges IS NULL
                )
                OR (
                    NOT inner_timetable.is_train_schedule_set
                    AND outer_timetable.timetable_type = 'DAILY'
                    AND inner_timetable.timetable_type = 'HOURLY'
                    AND NEW.ranges IS NOT NULL
                )
            )
    ) THEN
        RAISE EXCEPTION 'Invalid timetable_inheritance: only a train schedule set of the same type without ranges, or an HOURLY timetable with ranges in a DAILY timetable, can be included';
    END IF;

    RETURN NEW;
END;
$$;

-- A train schedule cannot move to a timetable of another type
CREATE FUNCTION check_train_schedule_timetable_type_unchanged()
    RETURNS TRIGGER
    LANGUAGE plpgsql
AS $$
BEGIN
    IF (SELECT timetable_type FROM timetable WHERE id = OLD.timetable_id)
        IS DISTINCT FROM (SELECT timetable_type FROM timetable WHERE id = NEW.timetable_id)
    THEN
        RAISE EXCEPTION 'Cannot move train_schedule to a timetable of a different timetable_type';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER trigger_check_train_schedule_timetable_type_unchanged
BEFORE UPDATE OF timetable_id ON train_schedule
FOR EACH ROW
WHEN (OLD.timetable_id IS DISTINCT FROM NEW.timetable_id)
EXECUTE FUNCTION check_train_schedule_timetable_type_unchanged();

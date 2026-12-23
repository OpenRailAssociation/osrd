-- Create a sandbox for each timetable holding train schedules,
-- link it to its parent and move the train schedules and linkings into it
DO $$
DECLARE
    parent RECORD;
    sandbox_id int8;
BEGIN
    FOR parent IN
        SELECT id, timetable_type
        FROM timetable
        WHERE NOT is_train_schedule_set
            AND id IN (SELECT timetable_id FROM train_schedule)
    LOOP
        INSERT INTO timetable (timetable_type, is_train_schedule_set)
        VALUES (parent.timetable_type, true)
        RETURNING id INTO sandbox_id;

        INSERT INTO timetable_inheritance (outer_timetable_id, inner_timetable_id)
        VALUES (parent.id, sandbox_id);

        UPDATE train_schedule SET timetable_id = sandbox_id WHERE timetable_id = parent.id;
        UPDATE train_schedule_linking SET timetable_id = sandbox_id WHERE timetable_id = parent.id;
    END LOOP;
END;
$$;

-- Sync exceptions with their train schedule
UPDATE train_schedule_exception
SET timetable_id = train_schedule.timetable_id
FROM train_schedule
WHERE train_schedule.id = train_schedule_exception.train_schedule_id
    AND train_schedule_exception.timetable_id <> train_schedule.timetable_id;

-- Remove the oldest duplicated exceptions: same occurrence, or same key
DELETE FROM train_schedule_exception
USING train_schedule_exception AS current_tse
WHERE current_tse.train_schedule_id = train_schedule_exception.train_schedule_id
    AND (
        current_tse.occurrence_index = train_schedule_exception.occurrence_index
        OR current_tse.key = train_schedule_exception.key
    )
    AND current_tse.id > train_schedule_exception.id;

-- Move the exceptions to the timetable of their train schedule (train schedule sets and sandboxes)
UPDATE train_schedule_exception
SET timetable_id = train_schedule.timetable_id
FROM train_schedule
WHERE train_schedule.id = train_schedule_exception.train_schedule_id
    AND train_schedule_exception.timetable_id <> train_schedule.timetable_id;

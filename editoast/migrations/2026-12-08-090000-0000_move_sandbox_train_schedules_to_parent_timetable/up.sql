-- Move train schedule from sandbox to parent timetable
UPDATE train_schedule
SET timetable_id = timetable_inheritance.outer_timetable_id
FROM timetable AS sandbox
INNER JOIN timetable_inheritance ON timetable_inheritance.inner_timetable_id = sandbox.id
WHERE train_schedule.timetable_id = sandbox.id
    AND sandbox.is_train_schedule_set
    AND sandbox.name IS NULL;

-- Sync exceptions with their train schedule
UPDATE train_schedule_exception
SET timetable_id = train_schedule.timetable_id
FROM train_schedule
WHERE train_schedule.id = train_schedule_exception.train_schedule_id
    AND train_schedule_exception.timetable_id <> train_schedule.timetable_id;

-- Move the linkings of the sandboxes
UPDATE train_schedule_linking
SET timetable_id = timetable_inheritance.outer_timetable_id
FROM timetable AS sandbox
INNER JOIN timetable_inheritance ON timetable_inheritance.inner_timetable_id = sandbox.id
WHERE train_schedule_linking.timetable_id = sandbox.id
    AND sandbox.is_train_schedule_set
    AND sandbox.name IS NULL;

-- Delete sandboxes
DELETE FROM train_schedule_set
USING timetable
WHERE timetable.id = train_schedule_set.timetable_id
    AND timetable.is_train_schedule_set
    AND timetable.name IS NULL;

-- Sandboxes created without a train_schedule_set
DELETE FROM timetable
WHERE is_train_schedule_set
    AND name IS NULL;

ALTER TABLE timetable DROP COLUMN train_schedule_set_id;

DROP TABLE train_schedule_set;
DROP FUNCTION check_train_schedule_set_timetable_id_is_immutable();

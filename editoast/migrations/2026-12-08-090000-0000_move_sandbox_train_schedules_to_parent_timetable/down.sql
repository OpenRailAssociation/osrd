-- Create a sandbox for each timetable holding train schedules,
-- We need to save the parent id during the migration (we put it temporary in description field)
INSERT INTO timetable (timetable_type, is_train_schedule_set, description)
SELECT timetable_type, true, id::text
FROM timetable
WHERE NOT is_train_schedule_set
    AND id IN (SELECT timetable_id FROM train_schedule);

-- Link each parent to its sandbox
-- (new sandboxes are the only train schedule sets without train_schedule_set_id yet)
INSERT INTO timetable_inheritance (outer_timetable_id, inner_timetable_id)
SELECT description::int8, id
FROM timetable
WHERE is_train_schedule_set
    AND train_schedule_set_id IS NULL;

-- Create the train_schedule_set of each new sandbox
INSERT INTO train_schedule_set (timetable_id)
SELECT id
FROM timetable
WHERE is_train_schedule_set
    AND train_schedule_set_id IS NULL;

-- Point the sandboxes to their train_schedule_set and clear the ids in the description
UPDATE timetable
SET train_schedule_set_id = train_schedule_set.id,
    description = ''
FROM train_schedule_set
WHERE train_schedule_set.timetable_id = timetable.id
    AND timetable.train_schedule_set_id IS NULL;

-- Move train schedules from parent timetable to sandbox (unnamed train schedule set)
UPDATE train_schedule
SET timetable_id = timetable_inheritance.inner_timetable_id
FROM timetable AS sandbox
INNER JOIN timetable_inheritance ON timetable_inheritance.inner_timetable_id = sandbox.id
WHERE train_schedule.timetable_id = timetable_inheritance.outer_timetable_id
    AND sandbox.is_train_schedule_set
    AND sandbox.name IS NULL;

-- Sync exceptions with their train schedule
UPDATE train_schedule_exception
SET timetable_id = train_schedule.timetable_id
FROM train_schedule
WHERE train_schedule.id = train_schedule_exception.train_schedule_id
    AND train_schedule_exception.timetable_id <> train_schedule.timetable_id;

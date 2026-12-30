ALTER TABLE timetable DROP COLUMN train_schedule_set_id;

DROP TABLE train_schedule_set;
DROP FUNCTION check_train_schedule_set_timetable_id_is_immutable();

-- Group F demo data (agent_docs/design.md §21.2): yesterday's shift in warehouse 1 for Jack,
-- Ted, Fred and Sam: their punches, a dozen finished tasks each with their start and finish
-- events, and two indirect activities, so the Labor page and "My day" have something to show.
-- The tasks are settled (standard and actual time) at startup.

INSERT INTO timeclock (user_id, clock_in, clock_out)
SELECT u.id, datetime('now', '-1 day', 'start of day', '+8 hours'), datetime('now', '-1 day', 'start of day', '+16 hours')
FROM users u WHERE u.id IN (2, 3, 4, 5);

-- Each worker's pace: Jack is quick, Sam slow.
CREATE TEMP TABLE demo_labor AS
WITH RECURSIVE n(k) AS (SELECT 0 UNION ALL SELECT k + 1 FROM n WHERE k < 11),
     people(user_id, pace) AS (VALUES (2, 0.85), (3, 1.0), (4, 1.2), (5, 1.5))
SELECT p.user_id, n.k,
    CASE n.k % 3 WHEN 0 THEN 'MOVE' WHEN 1 THEN 'RECEIVE' ELSE 'PUTAWAY' END AS kind,
    datetime('now', '-1 day', 'start of day', '+8 hours', '+' || (10 + n.k * 35) || ' minutes') AS started,
    CAST((CASE n.k % 3 WHEN 0 THEN 100 WHEN 1 THEN 90 ELSE 110 END + (n.k % 4) * 12) * p.pace AS INTEGER) AS seconds
FROM people p, n;

INSERT INTO work_tasks (warehouse_id, kind, status, assigned_to, lot_id, qty, pallet_id, claimed_at, started_at, finished_at, note,
    created_at, updated_at, created_by, updated_by)
SELECT 1, d.kind, 'DONE', d.user_id,
    CASE WHEN d.kind = 'MOVE' THEN (SELECT MIN(id) FROM lots WHERE warehouse_id = 1) END,
    CASE WHEN d.kind = 'MOVE' THEN 5 END,
    CASE WHEN d.kind <> 'MOVE' THEN (SELECT MIN(id) + d.k % 3 FROM pallets) END,
    d.started, d.started, datetime(d.started, '+' || d.seconds || ' seconds'), 'demo-labor',
    d.started, datetime(d.started, '+' || d.seconds || ' seconds'), d.user_id, d.user_id
FROM demo_labor d ORDER BY d.started, d.user_id;

INSERT INTO work_task_events (task_id, event, user_id, at)
SELECT t.id, e.event, t.assigned_to, CASE e.event WHEN 'STARTED' THEN t.started_at ELSE t.finished_at END
FROM work_tasks t, (SELECT 'STARTED' AS event UNION ALL SELECT 'DONE') e
WHERE t.note = 'demo-labor';

DROP TABLE demo_labor;

INSERT INTO indirect_activities (user_id, warehouse_id, activity, started_at, ended_at, note, created_by, updated_by) VALUES
    (3, 1, 'MEETING', datetime('now', '-1 day', 'start of day', '+9 hours'), datetime('now', '-1 day', 'start of day', '+9 hours', '+30 minutes'), 'Safety huddle', 3, 3),
    (5, 1, 'TRAINING', datetime('now', '-1 day', 'start of day', '+13 hours'), datetime('now', '-1 day', 'start of day', '+14 hours'), 'Reach truck', 5, 5);

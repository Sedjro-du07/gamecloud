-- 0035_benin_time.sql
-- Times typed on the platform used to be stored as if they were UTC, an
-- hour late for Benin (UTC+1): an event typed "17:30" started at 18:30
-- on the wall. They are now converted on the way in and out, so what was
-- already stored moves back an hour and keeps reading as it was typed.

-- A hand-marked attendance is dated at its event's start: move it along.
UPDATE attendance a
   SET scanned_at = a.scanned_at - INTERVAL '1 hour'
  FROM events e
 WHERE a.event_id = e.id AND a.marked_by IS NOT NULL AND a.scanned_at = e.starts_at;

UPDATE events
   SET starts_at = starts_at - INTERVAL '1 hour', ends_at = ends_at - INTERVAL '1 hour';

UPDATE game_jams
   SET starts_at      = starts_at      - INTERVAL '1 hour',
       ends_at        = ends_at        - INTERVAL '1 hour',
       voting_ends_at = voting_ends_at - INTERVAL '1 hour';

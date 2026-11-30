-- Attendance marked by hand.
--
-- When the QR code cannot be shown (a broken projector, a code that would
-- not generate), the organisers tick who was there. The row is the same as
-- a scan's, dated at the event's start so it counts in the right month;
-- `marked_by` says who vouched for it, and NULL means a scan.
ALTER TABLE attendance
    ADD COLUMN IF NOT EXISTS marked_by UUID REFERENCES users(id) ON DELETE SET NULL;

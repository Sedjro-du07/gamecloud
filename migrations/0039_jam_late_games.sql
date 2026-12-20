-- Late games: handed in or replaced after `late_after`, they lose
-- `late_penalty` percent of their final score and earn `late_xp`
-- participation XP instead of `participation_xp`.
ALTER TABLE game_jams
    ADD COLUMN late_after   TIMESTAMPTZ,
    ADD COLUMN late_penalty SMALLINT NOT NULL DEFAULT 0 CHECK (late_penalty BETWEEN 0 AND 100),
    ADD COLUMN late_xp      INTEGER CHECK (late_xp BETWEEN 0 AND 1000);

-- Winter Jam 2026: on time until 22:10 on 20 December, Benin time.
UPDATE game_jams
   SET late_after = '2026-12-20 22:10+01', late_penalty = 10, late_xp = 80
 WHERE title = 'Winter Jam 2026' AND results_published_at IS NULL;

-- 0038_jam_special_jury.sql
-- Two results per category: a special jury's and the votes'. Jurors need no
-- account: the Bureau gives each a private link, the only key to their page.

ALTER TABLE jam_categories
    ADD COLUMN kind   TEXT     NOT NULL DEFAULT 'Judged',
    ADD COLUMN weight SMALLINT NOT NULL DEFAULT 1,
    ADD CONSTRAINT jam_categories_kind CHECK (kind IN ('Judged', 'Overall', 'Public')),
    ADD CONSTRAINT jam_categories_weight CHECK (weight BETWEEN 0 AND 100);
COMMENT ON COLUMN jam_categories.kind IS
    'Judged: jury and votes. Overall: worked out from the judged ones, by weight. Public: votes only.';

CREATE TABLE jam_jurors (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    jam_id      UUID NOT NULL REFERENCES game_jams(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    token       TEXT NOT NULL UNIQUE,
    invited_by  UUID REFERENCES users(id) ON DELETE SET NULL,
    invited_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    accepted_at TIMESTAMPTZ,
    CONSTRAINT jam_jurors_name_len CHECK (char_length(btrim(name)) BETWEEN 1 AND 80)
);
CREATE INDEX jam_jurors_jam_idx ON jam_jurors (jam_id, invited_at);

CREATE TABLE jam_jury_votes (
    category_id UUID NOT NULL REFERENCES jam_categories(id) ON DELETE CASCADE,
    team_id     UUID NOT NULL REFERENCES jam_teams(id) ON DELETE CASCADE,
    juror_id    UUID NOT NULL REFERENCES jam_jurors(id) ON DELETE CASCADE,
    jam_id      UUID NOT NULL REFERENCES game_jams(id) ON DELETE CASCADE,
    score       SMALLINT NOT NULL,
    voted_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (category_id, team_id, juror_id),
    CONSTRAINT jam_jury_votes_score CHECK (score BETWEEN 1 AND 5)
);
CREATE INDEX jam_jury_votes_jam_idx ON jam_jury_votes (jam_id);

-- The jam under way: the best game is worked out, and the public gets its own prize.
UPDATE jam_categories c
   SET kind = CASE WHEN lower(btrim(c.name)) = 'meilleur jeu' THEN 'Overall' ELSE 'Judged' END,
       weight = CASE lower(btrim(c.name))
                    WHEN 'gameplay' THEN 35
                    WHEN 'originalité' THEN 25
                    WHEN 'direction artistique' THEN 20
                    WHEN 'finition' THEN 20
                    ELSE 1 END
  FROM game_jams j
 WHERE j.id = c.jam_id AND j.title = 'Winter Jam 2026' AND j.results_published_at IS NULL;

INSERT INTO jam_categories (jam_id, name, reward, xp_reward, position, kind)
SELECT j.id, 'Coup de cœur du public', 'Badge Vainqueur de Jam', 150,
       (SELECT COALESCE(MAX(position), 0) + 1 FROM jam_categories c WHERE c.jam_id = j.id), 'Public'
  FROM game_jams j
 WHERE j.title = 'Winter Jam 2026' AND j.results_published_at IS NULL
ON CONFLICT DO NOTHING;

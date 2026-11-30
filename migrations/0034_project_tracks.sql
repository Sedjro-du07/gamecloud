-- A project concerns one or several tracks, or the whole association.
--
-- `primary_track` stays (it routes the review and orders the lists); the
-- tracks a project concerns are listed here, the primary one included.
-- Their members are given push access to the repository.
CREATE TABLE IF NOT EXISTS project_tracks (
    project_id UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    track      TEXT NOT NULL,
    PRIMARY KEY (project_id, track)
);
CREATE INDEX IF NOT EXISTS project_tracks_track_idx ON project_tracks (track);

INSERT INTO project_tracks (project_id, track)
SELECT id, primary_track FROM projects
ON CONFLICT DO NOTHING;

-- Open to every member, whatever their tracks. Only the President, the
-- Vice-President and the Secretary may open a project this way.
ALTER TABLE projects ADD COLUMN IF NOT EXISTS open_to_all BOOLEAN NOT NULL DEFAULT FALSE;

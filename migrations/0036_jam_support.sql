-- 0036_jam_support.sql
-- The slides a jam is presented with: one file per jam, added by the Bureau,
-- replaceable at any time. Stored with the jam entries, under a random name.

CREATE TABLE jam_supports (
    jam_id       UUID PRIMARY KEY REFERENCES game_jams(id) ON DELETE CASCADE,
    filename     TEXT NOT NULL,
    size_bytes   BIGINT NOT NULL,
    checksum     TEXT NOT NULL,
    storage_name TEXT NOT NULL,
    added_by     UUID REFERENCES users(id) ON DELETE SET NULL,
    added_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT jam_supports_size CHECK (size_bytes BETWEEN 1 AND 524288000)
);

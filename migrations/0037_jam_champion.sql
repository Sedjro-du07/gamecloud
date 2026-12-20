-- 0037_jam_champion.sql
-- A badge for the best game of a jam, above the per-category winner's.
ALTER TABLE special_badges DROP CONSTRAINT special_badges_type_valid;
ALTER TABLE special_badges ADD CONSTRAINT special_badges_type_valid CHECK (
    badge_type IN (
        'FoundingMember', 'Alumni', 'ExternalMentor', 'GameJamWinner', 'GameJamChampion',
        'GameJamParticipant', 'BugHunter', 'Contributor', 'Streaker',
        'BlockMaster', 'MultiTracker', 'Validator', 'Mentor',
        'TopContributor', 'NightOwl', 'SpeedRunner'
    )
);

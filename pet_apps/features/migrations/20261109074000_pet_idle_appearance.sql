ALTER TABLE pet_profile
ADD COLUMN profile_revision INTEGER NOT NULL DEFAULT 0 CHECK (profile_revision BETWEEN 0 AND 4294967295);

CREATE UNIQUE INDEX pet_profile_owner_anchor ON pet_profile (owner_id, id);

-- Retired assets remain accountable until a verified filesystem cleanup can remove them.
CREATE TABLE
    pet_appearance_asset (
        owner_id TEXT NOT NULL,
        pet_id TEXT NOT NULL,
        pose_code TEXT NOT NULL CHECK (pose_code = 'idle'),
        asset_id TEXT NOT NULL UNIQUE,
        sha256 TEXT NOT NULL CHECK (length (sha256) = 64),
        size_bytes INTEGER NOT NULL CHECK (size_bytes BETWEEN 1 AND 2097152),
        width INTEGER NOT NULL CHECK (width BETWEEN 1 AND 512),
        height INTEGER NOT NULL CHECK (height BETWEEN 1 AND 512),
        created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
        PRIMARY KEY (owner_id, pet_id, pose_code, asset_id)
    );

CREATE TABLE
    pet_appearance_override (
        owner_id TEXT NOT NULL,
        pet_id TEXT NOT NULL,
        pose_code TEXT NOT NULL CHECK (pose_code = 'idle'),
        asset_id TEXT NOT NULL,
        PRIMARY KEY (owner_id, pet_id, pose_code),
        FOREIGN KEY (owner_id, pet_id) REFERENCES pet_profile (owner_id, id) ON DELETE CASCADE,
        FOREIGN KEY (owner_id, pet_id, pose_code, asset_id) REFERENCES pet_appearance_asset (owner_id, pet_id, pose_code, asset_id)
    );

CREATE TABLE
    pet_appearance_operation (
        operation_id TEXT NOT NULL PRIMARY KEY,
        owner_id TEXT NOT NULL,
        pet_id TEXT NOT NULL,
        request_hash TEXT NOT NULL CHECK (length (request_hash) = 64),
        committed_revision INTEGER NOT NULL,
        FOREIGN KEY (owner_id, pet_id) REFERENCES pet_profile (owner_id, id) ON DELETE CASCADE
    );
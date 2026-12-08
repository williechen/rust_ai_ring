-- Forward-only A16 candidate. Existing machine and report source tables stay intact.
CREATE TABLE service_source (
    source_id UUID PRIMARY KEY,
    owner_id TEXT NOT NULL REFERENCES uac_user(id) ON DELETE RESTRICT,
    display_name TEXT NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 100),
    source_code TEXT COLLATE "C" NOT NULL CHECK (
        char_length(source_code) BETWEEN 1 AND 64
        AND source_code ~ '^[A-Za-z0-9][A-Za-z0-9_-]*$'
    ),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT service_source_owner_code_key UNIQUE (owner_id, source_code)
);

INSERT INTO uac_acl (id, acl_name, acl_path, acl_category, acl_parent_id, acl_status, created_at, updated_at)
VALUES ('analytics-source-registry', '來源配對', '/sources', 'page', 'analytics-token', 'active', now(), now()),
       ('analytics-source-registry-read', '讀取來源', 'read', 'action', 'analytics-source-registry', 'active', now(), now()),
       ('analytics-source-registry-create', '登錄來源', 'create', 'action', 'analytics-source-registry', 'active', now(), now()),
       ('analytics-source-registry-read-all', '讀取全部登錄來源', 'read-all', 'action', 'analytics-source-registry', 'active', now(), now());
-- Default grants only; effective access is evaluated by the existing ACL resolver.
INSERT INTO uac_role_acl(role_id, acl_id, created_at)
SELECT 'analytics-admin', id, now()
FROM uac_acl
WHERE id = 'analytics-source-registry' OR acl_parent_id = 'analytics-source-registry';
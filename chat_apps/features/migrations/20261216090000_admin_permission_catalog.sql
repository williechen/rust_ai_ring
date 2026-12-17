INSERT INTO
    uac_acl (id, acl_name, acl_path, acl_category, acl_parent_id, acl_status, created_at, updated_at)
VALUES
    ('chat-admin-permissions', '權限定義', '/admin/permissions', 'page', 'chat-admin-root', 'active', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
  , ('chat-admin-permissions-read', '查詢權限定義', 'read', 'action', 'chat-admin-permissions', 'active', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
;

INSERT INTO
    uac_role_acl (role_id, acl_id, created_at)
SELECT
    'chat-admin'
  , id
  , CURRENT_TIMESTAMP
FROM
    uac_acl
WHERE
    id IN ('chat-admin-permissions', 'chat-admin-permissions-read')
    AND EXISTS (
        SELECT
            1
        FROM
            uac_role
        WHERE
            id = 'chat-admin'
    )
;
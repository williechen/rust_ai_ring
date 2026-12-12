INSERT INTO
    uac_acl (id, acl_name, acl_path, acl_category, acl_parent_id, acl_status, created_at, updated_at)
VALUES
    ('chat-admin-roles', '管理角色', '/admin/roles', 'page', 'chat-admin-root', 'active', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
  , ('chat-admin-roles-read', '查詢管理角色', 'read', 'action', 'chat-admin-roles', 'active', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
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
    id IN ('chat-admin-roles', 'chat-admin-roles-read')
    AND EXISTS (
        SELECT
            1
        FROM
            uac_role
        WHERE
            id = 'chat-admin'
    )
;
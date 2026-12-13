INSERT INTO
    uac_acl (id, acl_name, acl_path, acl_category, acl_parent_id, acl_status, created_at, updated_at)
VALUES
    ('chat-admin-roles-create', '建立管理角色', 'create', 'action', 'chat-admin-roles', 'active', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
;

INSERT INTO
    uac_role_acl (role_id, acl_id, created_at)
SELECT
    'chat-admin'
  , 'chat-admin-roles-create'
  , CURRENT_TIMESTAMP
WHERE
    EXISTS (
        SELECT
            1
        FROM
            uac_role
        WHERE
            id = 'chat-admin'
    )
;
-- 保留原有角色及操作授權，變更管理頁面路徑。
UPDATE uac_acl
SET
    acl_path = CASE id
        WHEN 'chat-admin-roles' THEN '/acl/acl1001/page/roles'
        WHEN 'chat-admin-permissions' THEN '/acl/acl1001/page'
        ELSE acl_path
    END
  , updated_at = CURRENT_TIMESTAMP
WHERE
    acl_category = 'page'
    AND id IN ('chat-admin-roles', 'chat-admin-permissions')
;
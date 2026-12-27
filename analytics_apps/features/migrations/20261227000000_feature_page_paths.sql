-- 保留既有 ACL 識別與授權，僅遷移其對應的業務頁面路徑。
UPDATE uac_acl
SET
    acl_path = CASE id
        WHEN 'analytics-accounts' THEN '/usr/usr1001/page'
        WHEN 'analytics-dashboard' THEN '/rpt/rpt1001/page'
        WHEN 'analytics-chat' THEN '/rpt/rpt1001/page?source=web_chat'
        WHEN 'analytics-pet' THEN '/rpt/rpt1001/page?source=desktop_pet'
        WHEN 'analytics-summary' THEN '/rpt/rpt1001/read-summary/{source}'
        WHEN 'analytics-kind' THEN '/rpt/rpt1001/read-event-summary/{source}/{event_type}'
        WHEN 'analytics-export' THEN '/rpt/rpt1001/export-summary/{source}'
        WHEN 'analytics-password' THEN '/sso/sso1002/page'
        WHEN 'analytics-session' THEN '/sam/sam1001/page'
        WHEN 'analytics-roles' THEN '/acl/acl1001/page/roles'
        WHEN 'analytics-acls' THEN '/acl/acl1001/page/permissions'
        WHEN 'analytics-source-registry' THEN '/sdm/sdm1001/page'
        ELSE acl_path
    END
  , updated_at = now ()
WHERE
    acl_category = 'page'
    AND id IN (
        'analytics-accounts'
      , 'analytics-dashboard'
      , 'analytics-chat'
      , 'analytics-pet'
      , 'analytics-summary'
      , 'analytics-kind'
      , 'analytics-export'
      , 'analytics-password'
      , 'analytics-session'
      , 'analytics-roles'
      , 'analytics-acls'
      , 'analytics-source-registry'
    )
;
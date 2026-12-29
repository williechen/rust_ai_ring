-- 保留既有 ACL 識別與授權，僅遷移其對應的業務頁面路徑。
UPDATE uac_acl
SET
  acl_path = CASE id
    WHEN 'analytics-accounts' THEN '/usr/usr1001/index'
    WHEN 'analytics-dashboard' THEN '/rpt/rpt1001/index'
    WHEN 'analytics-chat' THEN '/rpt/rpt1001/index?source=web_chat'
    WHEN 'analytics-pet' THEN '/rpt/rpt1001/index?source=desktop_pet'
    WHEN 'analytics-summary' THEN '/rpt/rpt1001/rat/read-summary/{source}'
    WHEN 'analytics-kind' THEN '/rpt/rpt1001/rat/read-event-summary/{source}/{event_type}'
    WHEN 'analytics-export' THEN '/rpt/rpt1001/rat/export-summary/{source}'
    WHEN 'analytics-password' THEN '/sso/sso1002/index'
    WHEN 'analytics-session' THEN '/sam/sam1001/index'
    WHEN 'analytics-roles' THEN '/acl/acl1001/roles'
    WHEN 'analytics-acls' THEN '/acl/acl1001/permissions'
    WHEN 'analytics-source-registry' THEN '/sdm/sdm1001/index'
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
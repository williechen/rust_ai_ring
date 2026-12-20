CREATE UNIQUE INDEX uq_uac_user_email ON uac_user (LOWER(TRIM(user_email)))
;
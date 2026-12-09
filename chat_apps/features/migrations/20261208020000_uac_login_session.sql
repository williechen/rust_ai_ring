-- 延用管理身分 uac_user；前台會員帳號、等待及工作階段不變。
CREATE UNIQUE INDEX idx_uac_user_account_ci ON uac_user (lower(user_acnt));

CREATE UNIQUE INDEX idx_uac_user_email_ci ON uac_user (lower(user_email));

CREATE TABLE
    uac_login_session (
        id TEXT PRIMARY KEY NOT NULL,
        user_id TEXT NOT NULL REFERENCES uac_user (id) ON DELETE CASCADE,
        token_hash TEXT NOT NULL UNIQUE CHECK (
            length (token_hash) = 64
            AND token_hash NOT GLOB '*[^0-9a-f]*'
        ),
        restricted INTEGER NOT NULL CHECK (restricted IN (0, 1)),
        expires_at INTEGER NOT NULL,
        created_at INTEGER NOT NULL DEFAULT (unixepoch ()),
        CHECK (expires_at > created_at)
    ) STRICT;

CREATE INDEX idx_uac_login_session_user_expires ON uac_login_session (user_id, expires_at);

-- 等待使用十進位文字，與共用策略的任意精度運算相容。
CREATE TABLE
    uac_login_attempt (
        user_id TEXT PRIMARY KEY NOT NULL REFERENCES uac_user (id) ON DELETE CASCADE,
        failures TEXT NOT NULL DEFAULT '0' CHECK (
            length (failures) > 0
            AND failures NOT GLOB '*[^0-9]*'
        ),
        next_delay TEXT NOT NULL DEFAULT '0' CHECK (
            length (next_delay) > 0
            AND next_delay NOT GLOB '*[^0-9]*'
        ),
        blocked_until TEXT NOT NULL DEFAULT '0' CHECK (
            length (blocked_until) > 0
            AND blocked_until NOT GLOB '*[^0-9]*'
        )
    ) STRICT;
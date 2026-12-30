-- Sessions and sign-in security (design.md §24.1–§24.2): short-lived access tokens with rotating
-- refresh tokens (KI-55), and the SSO discovery cache (KI-53).
CREATE TABLE IF NOT EXISTS refresh_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- SHA-256 of the token; the token itself is never stored.
    token_hash TEXT NOT NULL UNIQUE,
    user_id INTEGER NOT NULL REFERENCES users(id),
    -- Every token rotated from one sign-in shares a family; reusing a rotated token revokes it.
    family_id TEXT NOT NULL,
    client TEXT NOT NULL CHECK (client IN ('WEB', 'MOBILE')),
    device_id TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMP NOT NULL,
    revoked_at TIMESTAMP,
    -- ROTATED, LOGOUT, REUSED, ROLE_CHANGED, DEACTIVATED, PASSWORD_CHANGED, PIN_CHANGED,
    -- COMPANY_REMOVED, LOGOUT_EVERYWHERE
    revoked_reason TEXT
);
CREATE INDEX IF NOT EXISTS idx_refresh_tokens_user ON refresh_tokens (user_id, revoked_at);
CREATE INDEX IF NOT EXISTS idx_refresh_tokens_family ON refresh_tokens (family_id);

-- Minutes an access token lasts: the longest a removed user can keep working.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'access_token_minutes', '5'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'access_token_minutes');
-- A web session ends this many hours after its last use.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'refresh_web_hours', '12'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'refresh_web_hours');
-- A handheld session ends this many days after its last use.
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'refresh_mobile_days', '30'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'refresh_mobile_days');

-- Minutes the identity provider's discovery document is kept (design.md §24.2).
INSERT INTO settings (warehouse_id, name, value) SELECT 0, 'oidc_discovery_cache_minutes', '60'
    WHERE NOT EXISTS (SELECT 1 FROM settings WHERE warehouse_id = 0 AND name = 'oidc_discovery_cache_minutes');

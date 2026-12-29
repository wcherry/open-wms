-- The control database (design.md §24.6; KI-54): which tenants exist and who administers the
-- platform. Not a tenant database: no warehouse data lives here.

CREATE TABLE IF NOT EXISTS tenants (
    code VARCHAR(32) PRIMARY KEY,
    name VARCHAR(128) NOT NULL,
    database_url VARCHAR(1024) NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'SUSPENDED')),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP
);

-- Platform admins manage tenants only: they can't sign in to a tenant or read its data.
-- Sign-in needs the password and a TOTP code (RFC 6238).
CREATE TABLE IF NOT EXISTS platform_admins (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username VARCHAR(64) NOT NULL UNIQUE,
    password_hash VARCHAR(256) NOT NULL,
    totp_secret VARCHAR(64) NOT NULL,
    -- The last TOTP time step used, so a code works once
    last_totp_step BIGINT NOT NULL DEFAULT 0,
    failed_attempts INTEGER NOT NULL DEFAULT 0,
    locked_until timestamp,
    last_login_at timestamp,
    active BOOL NOT NULL DEFAULT true,
    created_at timestamp DEFAULT CURRENT_TIMESTAMP,
    updated_at timestamp DEFAULT CURRENT_TIMESTAMP
);

-- What platform admins did.
CREATE TABLE IF NOT EXISTS platform_audit (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    admin_id BIGINT NOT NULL,
    action VARCHAR(32) NOT NULL,
    tenant_code VARCHAR(32),
    detail VARCHAR(512),
    created_at timestamp DEFAULT CURRENT_TIMESTAMP
);

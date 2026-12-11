# Authentication

## Route Protection

Protected routes require `AuthenticatedUser` as a handler parameter. Actix automatically rejects invalid/missing tokens (401).

```rust
#[get("/warehouses")]
pub async fn get_warehouses(
    auth: AuthenticatedUser,          // ← protects the route
    app_state: web::Data<AppState>,
) -> Result<HttpResponse, Error> { ... }
```

Public routes (no `AuthenticatedUser`): `/api/login`, `/api/pin/login` only.

## Token Transmission

Extractor checks cookie first, then `Authorization: Bearer <token>` header:
- Browser frontend: uses cookie (set automatically on login)
- Mobile/API clients: use `Authorization: Bearer <token>` header

## JWT Claims

```rust
pub struct TokenClaims {
    pub sub: String,        // user ID (as string)
    pub role: String,       // e.g. "admin"
    pub tenant_id: String,  // hardcoded "0"
    pub iat: usize,
    pub exp: usize,         // 12 hours from issue
}
```

`AuthenticatedUser` exposes `user_id: i64` and `role: String`.

## Role Checks

Use `has_admin_role()` for admin-only handlers:

```rust
has_admin_role(&auth)?;
```

Or inline for other roles:

```rust
if auth.role != "manager" {
    return Ok(HttpResponse::Unauthorized().json(...));
}
```

## Login Methods

| Method | Endpoint | Credential |
|--------|----------|------------|
| Password | `POST /api/login` | username + password (Argon2 hashed) |
| PIN | `POST /api/pin/login` | badge_code + badge_pin + device_id |

PIN login is for warehouse workers on mobile/handheld devices. Password login is for admin/desktop users.

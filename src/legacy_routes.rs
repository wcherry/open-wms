//! Deprecated singular API routes (T36).
//!
//! Resource routes are plural (`/api/loads`, `/api/warehouses/{id}`, ...). The singular paths
//! the clients used before (`/api/load`, `/api/warehouse/{id}`, ...) still work: they are
//! rewritten to the plural path before routing, and the response carries
//! `Deprecation: true` and a `Link` to the plural path.

use actix_web::dev::{Service, ServiceRequest, ServiceResponse};
use actix_web::http::header::{HeaderName, HeaderValue};
use actix_web::http::Uri;
use actix_web::Error;
use std::future::Future;

/// Singular first segments after `/api/`, and the plural ones that replace them.
const ALIASES: &[(&str, &str)] = &[
    ("exception", "exceptions"),
    ("item", "items"),
    ("load", "loads"),
    ("warehouse", "warehouses"),
    ("worker", "workers"),
];

/// The plural path for a deprecated `/api` path, or `None` if the path is current.
pub fn plural_path(path: &str) -> Option<String> {
    let rest = path.strip_prefix("/api/")?;
    let (first, tail) = match rest.split_once('/') {
        Some((first, tail)) => (first, tail),
        None => (rest, ""),
    };
    let plural = match ALIASES.iter().find(|(singular, _)| *singular == first) {
        Some((_, plural)) => *plural,
        // `PATCH /api/items/` (trailing slash) was the old bulk item sync path.
        None if first == "items" && rest == "items/" => "items",
        None => return None,
    };
    Some(if tail.is_empty() { format!("/api/{plural}") } else { format!("/api/{plural}/{tail}") })
}

/// Middleware for the `/api` scope: rewrites deprecated paths and marks their responses.
pub fn rewrite<S, B>(
    mut req: ServiceRequest,
    srv: &S,
) -> impl Future<Output = Result<ServiceResponse<B>, Error>> + use<S, B>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error>,
{
    let successor = plural_path(req.path());
    if let Some(path) = &successor {
        let path_and_query = match req.uri().query() {
            Some(query) => format!("{path}?{query}"),
            None => path.clone(),
        };
        if let Ok(uri) = path_and_query.parse::<Uri>() {
            req.match_info_mut().get_mut().update(&uri);
            req.head_mut().uri = uri;
        }
    }
    let response = srv.call(req);
    async move {
        let mut response = response.await?;
        if let Some(path) = successor {
            let headers = response.headers_mut();
            headers.insert(HeaderName::from_static("deprecation"), HeaderValue::from_static("true"));
            if let Ok(link) = HeaderValue::from_str(&format!("<{path}>; rel=\"successor-version\"")) {
                headers.insert(actix_web::http::header::LINK, link);
            }
        }
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::plural_path;

    #[test]
    fn singular_paths_map_to_plural_ones() {
        assert_eq!(plural_path("/api/load").as_deref(), Some("/api/loads"));
        assert_eq!(plural_path("/api/load/3/pallets").as_deref(), Some("/api/loads/3/pallets"));
        assert_eq!(plural_path("/api/warehouse/1/storage/2").as_deref(), Some("/api/warehouses/1/storage/2"));
        assert_eq!(plural_path("/api/exception/7/actions").as_deref(), Some("/api/exceptions/7/actions"));
        assert_eq!(plural_path("/api/worker").as_deref(), Some("/api/workers"));
        assert_eq!(plural_path("/api/item").as_deref(), Some("/api/items"));
        assert_eq!(plural_path("/api/items/").as_deref(), Some("/api/items"));
    }

    #[test]
    fn current_paths_are_left_alone() {
        for path in ["/api/loads", "/api/warehouses/1", "/api/workers/timeclocks", "/api/mobile/worker", "/api/items", "/inventory", "/api"] {
            assert_eq!(plural_path(path), None, "{path}");
        }
    }
}

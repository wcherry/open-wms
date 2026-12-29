//! Outbound URLs an admin enters (webhooks) may not reach internal services (design.md §24.2,
//! KI-46).
//!
//! The host is resolved when the URL is saved and again at each delivery. Loopback, private
//! (RFC 1918), carrier-grade NAT, link-local (which includes the cloud metadata address
//! 169.254.169.254), unique-local IPv6 and unspecified addresses are refused unless
//! `ALLOW_PRIVATE_WEBHOOKS=true`. A delivery connects to the address that was checked, so the
//! name can't be re-pointed between the check and the request (DNS rebinding), and redirects are
//! never followed.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

fn blocked_v4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || a == 0
        // Carrier-grade NAT, 100.64.0.0/10
        || (a == 100 && (64..128).contains(&b))
        // IETF protocol assignments, 192.0.0.0/24
        || (a == 192 && b == 0 && ip.octets()[2] == 0)
}

fn blocked_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return blocked_v4(v4);
    }
    let first = ip.segments()[0];
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Unique local, fc00::/7
        || (first & 0xfe00) == 0xfc00
        // Link-local, fe80::/10
        || (first & 0xffc0) == 0xfe80
}

/// Whether an address is internal: never a webhook's target unless the deployment allows it.
pub fn is_internal(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => blocked_v4(v4),
        IpAddr::V6(v6) => blocked_v6(v6),
    }
}

/// A checked URL: its host and the address to connect to.
#[derive(Debug, Clone)]
pub struct Checked {
    pub host: String,
    pub addr: SocketAddr,
}

/// Resolves the URL's host and checks every address it resolves to. With `allow_private`, only
/// the form is checked.
pub async fn check(url: &str, allow_private: bool) -> Result<Checked, String> {
    let parsed = url::Url::parse(url).map_err(|_| format!("{url} isn't a URL"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(format!("{url} isn't an http or https URL"));
    }
    let host = parsed.host_str().filter(|h| !h.is_empty()).ok_or_else(|| format!("{url} has no host"))?.to_string();
    let port = parsed.port_or_known_default().unwrap_or(80);
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let addrs: Vec<SocketAddr> = match bare.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::time::timeout(Duration::from_secs(5), tokio::net::lookup_host((bare, port)))
            .await
            .map_err(|_| format!("Looking up {host} timed out"))?
            .map_err(|e| format!("{host} can't be found: {e}"))?
            .collect(),
    };
    let first = *addrs.first().ok_or_else(|| format!("{host} can't be found"))?;
    if !allow_private {
        if let Some(internal) = addrs.iter().find(|a| is_internal(a.ip())) {
            return Err(format!(
                "{host} is an internal address ({}); webhooks may only go to public addresses unless ALLOW_PRIVATE_WEBHOOKS is set",
                internal.ip()
            ));
        }
    }
    Ok(Checked { host: bare.to_string(), addr: first })
}

/// An HTTP client for one checked URL: it connects only to the checked address and follows no
/// redirects.
pub async fn client_for(url: &str, allow_private: bool, timeout: Duration) -> Result<reqwest::Client, String> {
    let checked = check(url, allow_private).await?;
    let mut builder = reqwest::Client::builder().timeout(timeout).redirect(reqwest::redirect::Policy::none());
    if checked.host.parse::<IpAddr>().is_err() {
        builder = builder.resolve(&checked.host, checked.addr);
    }
    builder.build().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_addresses_are_recognised() {
        for ip in ["127.0.0.1", "10.1.2.3", "172.16.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fd00::1", "fe80::1", "::ffff:10.0.0.1"] {
            assert!(is_internal(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "1.1.1.1", "172.32.0.1", "100.128.0.1", "2606:4700::1111"] {
            assert!(!is_internal(ip.parse().unwrap()), "{ip}");
        }
    }

    #[tokio::test]
    async fn urls_are_checked_by_what_they_resolve_to() {
        assert!(check("http://127.0.0.1:9/hook", false).await.unwrap_err().contains("internal address"));
        assert!(check("http://[::1]/hook", false).await.is_err());
        assert!(check("http://169.254.169.254/latest/meta-data", false).await.is_err());
        assert!(check("http://localhost:8080/", false).await.is_err(), "a name that resolves inside is refused too");
        assert!(check("ftp://example.com/", false).await.is_err());
        assert!(check("http://127.0.0.1:9/hook", true).await.is_ok());
        assert_eq!(check("https://93.184.215.14/x", false).await.unwrap().addr.port(), 443);
    }
}

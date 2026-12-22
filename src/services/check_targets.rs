//! Which addresses a check may reach. A monitor's URL is the user's, but the request leaves from our
//! server, so without these rules anyone could make it fetch loopback services, the private network
//! or the cloud metadata endpoint (SSRF).
//!
//! Three gates, because each misses something the others catch:
//! - [`PublicOnlyResolver`]: every hostname, on every connection and every redirect hop, is checked
//!   after DNS resolution, so a name that later resolves elsewhere (DNS rebinding) is still caught.
//! - [`blocked_reason`]: URLs that name an IP address directly never reach the resolver.
//! - [`redirect_policy`]: the same check for an IP address in a redirect's `Location`.

use std::error::Error;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use laravel::http::client::reqwest::dns::{Addrs, Name, Resolve, Resolving};
use laravel::http::client::reqwest::{Url, redirect};

/// The most redirects a check follows, as reqwest's default does.
pub const MAX_REDIRECTS: usize = 10;

/// Whether a check may connect to `ip`: public unicast only. IPv4 inside IPv6 (`::ffff:a.b.c.d`) is
/// judged as the IPv4 address it is.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(mapped) => is_public_v4(mapped),
            None => is_public_v6(ip),
        },
    }
}

/// Why a check may not request `url` without resolving anything, or `None` when it may try.
/// Hostnames are left to the resolver, except `localhost`, which never names another machine.
/// The URL parser has already normalised the host, so `http://2130706433/` arrives as `127.0.0.1`.
pub fn blocked_reason(url: &Url) -> Option<Blocked> {
    let host = url.host_str()?;
    let blocked = match host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        Ok(ip) => !is_public(ip),
        Err(_) => is_localhost(host),
    };

    blocked.then(|| Blocked(host.to_owned()))
}

/// Follow redirects, but not to an address `blocked_reason` refuses; hostnames go to the resolver.
pub fn redirect_policy() -> redirect::Policy {
    redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            return attempt.error("too many redirects");
        }
        match blocked_reason(attempt.url()) {
            Some(blocked) => attempt.error(blocked),
            None => attempt.follow(),
        }
    })
}

/// Resolves like the system does, then drops every address that isn't public. A name left with
/// none fails the connection.
pub struct PublicOnlyResolver;

impl Resolve for PublicOnlyResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();

        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|address| is_public(address.ip()))
                .collect();
            if addresses.is_empty() {
                return Err(Box::new(Blocked(host)) as Box<dyn Error + Send + Sync>);
            }

            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}

/// A target the rules refuse: the host as the URL or DNS gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocked(pub String);

impl Blocked {
    /// Starts every error a blocked check records, so it reads the same whichever gate caught it.
    pub const PREFIX: &str = "blocked: ";
}

impl fmt::Display for Blocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{} is a local, private or reserved address", Self::PREFIX, self.0)
    }
}

impl Error for Blocked {}

fn is_localhost(name: &str) -> bool {
    let name = name.trim_end_matches('.').to_ascii_lowercase();

    name == "localhost" || name.ends_with(".localhost")
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let reserved = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local() // 169.254.0.0/16, the cloud metadata endpoint among them
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || a == 0 // "this network"
        || (a == 100 && (64..128).contains(&b)) // 100.64.0.0/10, carrier-grade NAT
        || (a == 192 && b == 0 && c == 0) // 192.0.0.0/24, IETF protocol assignments
        || (a == 198 && (b == 18 || b == 19)) // 198.18.0.0/15, benchmarking
        || a >= 240; // 240.0.0.0/4, reserved

    !reserved
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let [first, second, ..] = ip.segments();
    let reserved = ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || ip.is_unique_local() // fc00::/7
        || ip.is_unicast_link_local() // fe80::/10
        || (first & 0xffc0) == 0xfec0 // fec0::/10, the deprecated site-local range
        || (first == 0x2001 && second == 0x0db8) // 2001:db8::/32, documentation
        || (first == 0x0064 && second == 0xff9b) // 64:ff9b::/96, NAT64 to any IPv4 address
        || ip.segments()[..6] == [0; 6]; // ::a.b.c.d, the deprecated IPv4-compatible form

    !reserved
}

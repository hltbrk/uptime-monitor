use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Proxies {
    /// The proxies whose `X-Forwarded-*` headers are believed: addresses or networks, comma
    /// separated. Behind Traefik (Coolify) every request comes from the proxy, so without this
    /// each rate limit would count all guests as one client. Empty trusts none.
    #[env("TRUSTED_PROXIES", separator = ",")]
    pub trusted: Vec<String>,
}

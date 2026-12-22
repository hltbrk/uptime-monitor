use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Monitoring {
    /// Let checks reach loopback, private and link-local addresses. Only for local development,
    /// where demo monitors watch sites on this machine; anywhere else it opens SSRF.
    #[env("MONITOR_ALLOW_PRIVATE_TARGETS", default = false)]
    pub allow_private_targets: bool,
}

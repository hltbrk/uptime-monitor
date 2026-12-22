//! One HTTP check of a monitor: send the request, time it, and classify what came back.

use std::time::Instant;

use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::Method;
use laravel::http::client::{Client, reqwest};
use laravel::prelude::*;

use crate::config::monitoring::Monitoring;
use crate::models::{HttpMethod, Monitor};
use crate::services::check_targets::{self, Blocked, PublicOnlyResolver};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    Up {
        status_code: i32,
        response_ms: i32,
    },
    UnexpectedStatus {
        status_code: i32,
        response_ms: i32,
        expected: i32,
    },
    Timeout,
    ConnectionFailed(String),
    /// The target is a local, private or reserved address; nothing was sent.
    Blocked(String),
}

/// The HTTP client checks go through: its own connection pool, with the SSRF gates of
/// `check_targets` unless the configuration lets checks reach private addresses.
pub struct CheckClient {
    http: Client,
    allow_private_targets: bool,
}

#[singleton]
async fn check_client(config: Section<Monitoring>) -> laravel::Result<CheckClient> {
    Ok(CheckClient::new(config.allow_private_targets))
}

impl CheckClient {
    pub fn new(allow_private_targets: bool) -> Self {
        // No proxy: one from the environment would resolve names itself, past our resolver...
        let http = Client::new().configure_transport(move |transport| {
            let transport = transport.no_proxy();
            if allow_private_targets {
                transport
            } else {
                transport
                    .dns_resolver(PublicOnlyResolver)
                    .redirect(check_targets::redirect_policy())
            }
        });

        Self {
            http,
            allow_private_targets,
        }
    }

    pub async fn run(&self, monitor: &Monitor) -> CheckResult {
        if !self.allow_private_targets
            && let Some(blocked) = reqwest::Url::parse(&monitor.url)
                .ok()
                .and_then(|url| check_targets::blocked_reason(&url))
        {
            return CheckResult::Blocked(blocked.to_string());
        }

        let method = match monitor.method {
            HttpMethod::Get => Method::GET,
            HttpMethod::Head => Method::HEAD,
        };
        let request = self
            .http
            .request(method, &monitor.url)
            .timeout(i64::from(monitor.timeout_ms).milliseconds());

        let started = Instant::now();
        let outcome = request.await;
        let response_ms = i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX);

        // 4xx/5xx arrive as Ok(response), so "down" is decided by comparing the status...
        match outcome {
            Ok(response) => {
                let status_code = i32::from(response.status().as_u16());
                if status_code == monitor.expected_status {
                    CheckResult::Up {
                        status_code,
                        response_ms,
                    }
                } else {
                    CheckResult::UnexpectedStatus {
                        status_code,
                        response_ms,
                        expected: monitor.expected_status,
                    }
                }
            }
            Err(error) if error.is_timeout() => CheckResult::Timeout,
            Err(error) => match blocked_cause(&error) {
                Some(blocked) => CheckResult::Blocked(blocked.to_string()),
                None => CheckResult::ConnectionFailed(error.to_string()),
            },
        }
    }
}

/// The resolver's or the redirect policy's refusal, wherever reqwest wrapped it in the error chain.
fn blocked_cause<'a>(error: &'a (dyn std::error::Error + 'static)) -> Option<&'a Blocked> {
    let mut cause = Some(error);
    while let Some(error) = cause {
        if let Some(blocked) = error.downcast_ref::<Blocked>() {
            return Some(blocked);
        }
        cause = error.source();
    }
    None
}

impl CheckResult {
    pub fn is_up(&self) -> bool {
        matches!(self, Self::Up { .. })
    }

    pub fn status_code(&self) -> Option<i32> {
        match self {
            Self::Up { status_code, .. } | Self::UnexpectedStatus { status_code, .. } => Some(*status_code),
            Self::Timeout | Self::ConnectionFailed(_) | Self::Blocked(_) => None,
        }
    }

    /// Only measured when a response arrived; a timeout's duration is just the configured limit.
    pub fn response_ms(&self) -> Option<i32> {
        match self {
            Self::Up { response_ms, .. } | Self::UnexpectedStatus { response_ms, .. } => Some(*response_ms),
            Self::Timeout | Self::ConnectionFailed(_) | Self::Blocked(_) => None,
        }
    }

    pub fn error(&self) -> Option<String> {
        match self {
            Self::Up { .. } => None,
            Self::UnexpectedStatus {
                status_code, expected, ..
            } => Some(format!("HTTP {status_code} (expected {expected})")),
            Self::Timeout => Some("timeout".to_owned()),
            Self::ConnectionFailed(reason) | Self::Blocked(reason) => Some(reason.clone()),
        }
    }
}

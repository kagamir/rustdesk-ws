//! Native self-hosted ID, presence and relay connections.
mod pin;

use crate::config::keys::{
    OPTION_CUSTOM_RENDEZVOUS_SERVER, OPTION_FORCE_RELAY_ONLY, OPTION_RELAY_SERVER,
    OPTION_WEBSOCKET_PORT, OPTION_WSS_CERT_FINGERPRINT,
};
use hbb_common::{
    bail,
    config::{self, Config},
    socket_client,
    websocket::WsFramedStream,
    ResultType, Stream,
};
use std::{
    net::{Ipv4Addr, Ipv6Addr},
    num::NonZeroU16,
};

pub fn enabled() -> bool {
    config::use_ws()
        && (!Config::get_option(OPTION_CUSTOM_RENDEZVOUS_SERVER).is_empty()
            || !config::EXE_RENDEZVOUS_SERVER.read().unwrap().is_empty()
            || !config::PROD_RENDEZVOUS_SERVER.read().unwrap().is_empty())
}

/// Device-wide policy, independent of per-peer preferences and WebSocket mode.
pub fn force_relay() -> bool {
    Config::get_bool_option(OPTION_FORCE_RELAY_ONLY)
}

#[derive(Clone, Copy)]
pub enum SessionRoute {
    Peer,
    NativeRelay,
    WebSocketRelay,
}

impl SessionRoute {
    pub fn from_stream(stream: &Stream, via_relay: bool) -> Self {
        // A TURN pair can report direct=false. Only a RustDesk relay qualifies.
        match (via_relay, stream) {
            (true, Stream::WebSocket(_)) if enabled() => Self::WebSocketRelay,
            (true, Stream::Tcp(_)) => Self::NativeRelay,
            _ => Self::Peer,
        }
    }

    pub fn blocked(self) -> bool {
        match self {
            Self::Peer => force_relay(),
            Self::NativeRelay => force_relay() && config::use_ws(),
            Self::WebSocketRelay => false,
        }
    }

    /// Pin across reads and writes so traffic cannot postpone the check.
    pub async fn wait_until_blocked(self) {
        if matches!(self, Self::WebSocketRelay) {
            return std::future::pending().await;
        }
        while !self.blocked() {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Service {
    Id,
    Relay,
}

pub fn ipv6_literal(host: &str) -> Option<Ipv6Addr> {
    host.strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host)
        .parse()
        .ok()
}

fn server_parts(server: &str) -> Option<(String, Option<&str>)> {
    // Only bracketed IPv6 addresses can carry an explicit port.
    let (host, port) = match server.rsplit_once(':') {
        Some((host, port)) if !host.contains(':') || host.ends_with(']') => (host, Some(port)),
        _ => (server, None),
    };
    if let Some(ip) = ipv6_literal(host) {
        return Some((format!("[{ip}]"), port));
    }
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        return None;
    }
    Some((host.to_owned(), port))
}

fn secure_endpoint(
    target: &str,
    service: Service,
    id: &str,
    relay: &str,
    override_port: &str,
) -> ResultType<String> {
    let Some((host, port)) = server_parts(target) else {
        bail!("Invalid private WebSocket server address");
    };
    if let Some(port) = port {
        port.parse::<NonZeroU16>()?;
    } else if !host.starts_with('[') && host.parse::<Ipv4Addr>().is_err() {
        bail!("Expected a private RustDesk server address and port");
    }
    if config::is_official_server(&host) {
        bail!("Official RustDesk services are disabled");
    }

    // Only trust ports in local settings. The target may carry a synthetic
    // RustDesk port, or a relay address announced by the other peer.
    let mut authority = host.clone();
    for server in [if service == Service::Relay { relay } else { "" }, id] {
        let Some((name, port)) = server_parts(server) else {
            continue;
        };
        if !name.eq_ignore_ascii_case(&host) {
            continue;
        }
        let port = if override_port.is_empty() {
            port.unwrap_or_default()
        } else {
            override_port
        };
        if !port.is_empty() {
            let port = port.parse::<NonZeroU16>()?;
            authority = format!("{host}:{port}");
            break;
        }
    }
    let path = match service {
        Service::Id => "/ws/id",
        Service::Relay => "/ws/relay",
    };
    Ok(format!("wss://{authority}{path}"))
}

pub async fn connect_tcp(target: impl AsRef<str>, ms_timeout: u64) -> ResultType<Stream> {
    connect(target.as_ref(), Service::Id, ms_timeout).await
}

pub async fn connect_relay(target: impl AsRef<str>, ms_timeout: u64) -> ResultType<Stream> {
    connect(target.as_ref(), Service::Relay, ms_timeout).await
}

async fn connect(target: &str, service: Service, ms_timeout: u64) -> ResultType<Stream> {
    if !config::is_self_hosted_server(target) {
        bail!("Configure a self-hosted server");
    }
    if !enabled() {
        // A cross-server ID can supply a target even without a local ID server.
        // In that case the legacy connector could choose plaintext WebSocket.
        if config::use_ws() && force_relay() {
            bail!("Configure a self-hosted ID server for WSS relay");
        }
        return socket_client::connect_tcp(target, ms_timeout).await;
    }
    if config::allow_insecure_tls_fallback() {
        bail!("Disable insecure TLS fallback to use private WSS");
    }
    // The singular getter appends :21116 to a bare domain or IPv4. Use the original
    // address so an explicit :21116 is distinguishable from the HTTPS default.
    let servers = Config::get_rendezvous_servers();
    let url = secure_endpoint(
        target,
        service,
        servers.first().map(String::as_str).unwrap_or_default(),
        &Config::get_option(OPTION_RELAY_SERVER),
        &Config::get_option(OPTION_WEBSOCKET_PORT),
    )?;
    let fingerprint = Config::get_option(OPTION_WSS_CERT_FINGERPRINT);
    let ws = if fingerprint.is_empty() {
        WsFramedStream::new(url, None, ms_timeout).await?
    } else {
        WsFramedStream::new_with_tls_config(&url, ms_timeout, pin::config(&fingerprint)?).await?
    };
    Ok(Stream::WebSocket(ws))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_and_relay_share_any_configured_port() {
        for port in [1, 2, 443, 8443, 21115, 21116, 21117, 65535] {
            let addr = format!("rd.example:{port}");
            for (service, path) in [(Service::Id, "id"), (Service::Relay, "relay")] {
                assert_eq!(
                    secure_endpoint(&addr, service, &addr, "", "").unwrap(),
                    format!("wss://{addr}/ws/{path}")
                );
            }
        }
    }

    #[test]
    fn only_local_settings_choose_the_proxy_port() {
        assert_eq!(
            secure_endpoint("rd:21116", Service::Id, "rd", "", "").unwrap(),
            "wss://rd/ws/id"
        );
        assert_eq!(
            secure_endpoint("127.0.0.1:21116", Service::Id, "127.0.0.1", "", "").unwrap(),
            "wss://127.0.0.1/ws/id"
        );
        assert_eq!(
            secure_endpoint("::1", Service::Id, "::1", "", "").unwrap(),
            "wss://[::1]/ws/id"
        );
        for (target, id, relay, port, expected) in [
            ("10.0.0.1:21117", "10.0.0.1:443", "", "", "10.0.0.1:443"),
            ("[::1]:21117", "rd", "[::1]:9443", "", "[::1]:9443"),
            ("[fd00::1]:21117", "fd00::1", "", "8443", "[fd00::1]:8443"),
            ("rd:21117", "rd", "", "", "rd"),
            ("rd:21117", "rd:8443", "rd:9443", "", "rd:9443"),
            ("rd:21117", "rd:21116", "", "8443", "rd:8443"),
            ("relay:21117", "rd:8443", "RELAY:7443", "", "relay:7443"),
            ("other:123", "rd:8443", "relay", "7443", "other"),
        ] {
            assert_eq!(
                secure_endpoint(target, Service::Relay, id, relay, port).unwrap(),
                format!("wss://{expected}/ws/relay")
            );
        }
        for port in ["0", "65536", "abc"] {
            assert!(secure_endpoint("rd:21116", Service::Id, "rd", "", port).is_err());
        }
    }

    #[test]
    fn private_endpoints_reject_official_hosts() {
        for service in [Service::Id, Service::Relay] {
            for host in ["rustdesk.com:443", "RS-NY.RustDesk.Com.:21116"] {
                assert!(secure_endpoint(host, service, "rd", "", "").is_err());
            }
            assert!(secure_endpoint("my-rustdesk.com:443", service, "rd", "", "").is_ok());
        }
    }

    #[test]
    fn rejects_invalid_hosts_urls_and_ports() {
        for invalid in [
            "[::no]:21117",
            "[::1]:0",
            "127.0.0.1:65536",
            "ws://host:21116",
            "a@b:21116",
            "host:0",
            "host:65536",
        ] {
            assert!(
                secure_endpoint(invalid, Service::Id, "host", "", "").is_err(),
                "{:?}",
                invalid
            );
        }
    }
}

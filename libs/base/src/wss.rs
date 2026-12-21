//! Native self-hosted ID, presence and relay connections.
use crate::config::keys::OPTION_CUSTOM_RENDEZVOUS_SERVER;
use hbb_common::{
    bail,
    config::{self, Config},
    socket_client,
    websocket::{check_ws, WsFramedStream},
    ResultType, Stream,
};

pub fn enabled() -> bool {
    config::use_ws()
        && (!Config::get_option(OPTION_CUSTOM_RENDEZVOUS_SERVER).is_empty()
            || !config::EXE_RENDEZVOUS_SERVER.read().unwrap().is_empty()
            || !config::PROD_RENDEZVOUS_SERVER.read().unwrap().is_empty())
}

fn secure_endpoint(target: &str) -> ResultType<String> {
    let Some((host, port)) = socket_client::split_host_port(target) else {
        bail!("Expected a private RustDesk server domain and port");
    };
    if port > u16::MAX as i32
        || host.is_empty()
        || hbb_common::is_ip_str(target)
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        bail!("Private WebSocket connections require a DNS name");
    }
    // Keep the shared port/path mapping, independent of any optional HTTP API.
    let url = check_ws(target);
    match url
        .strip_prefix("ws://")
        .or_else(|| url.strip_prefix("wss://"))
    {
        Some(address) => Ok(format!("wss://{address}")),
        None => bail!("Could not resolve private WebSocket endpoint"),
    }
}

pub async fn connect_tcp(target: impl AsRef<str>, ms_timeout: u64) -> ResultType<Stream> {
    let target = target.as_ref();
    if !enabled() {
        return socket_client::connect_tcp(target, ms_timeout).await;
    }
    if config::allow_insecure_tls_fallback() {
        bail!("Disable insecure TLS fallback to use private WSS");
    }
    let url = secure_endpoint(target)?;
    Ok(Stream::WebSocket(
        WsFramedStream::new(url, None, ms_timeout).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_plain_ip_and_url_inputs() {
        for invalid in [
            "127.0.0.1:21116",
            "[::1]:21117",
            "ws://host:21116",
            "a@b:21116",
            "host:65536",
        ] {
            assert!(secure_endpoint(invalid).is_err(), "{invalid:?}");
        }
    }
}

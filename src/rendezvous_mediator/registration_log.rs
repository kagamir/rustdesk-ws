//! The self-hosted client registers with one ID server at a time.
//! Keep the previous failure readable while the next attempt is in progress.
use std::sync::Mutex;

static LOG: Mutex<RegistrationLog> = Mutex::new(RegistrationLog {
    current: String::new(),
    failure: String::new(),
});

#[derive(Default)]
struct RegistrationLog {
    current: String,
    failure: String,
}

fn timestamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl RegistrationLog {
    fn start(&mut self, transport: &str) {
        self.current = format!("[{}] ID server · {transport}", timestamp());
    }

    fn fail(&mut self, reason: &str) {
        // Keep transport errors, never request headers, URL credentials or query strings.
        let detail = reason.lines().next().unwrap_or_default();
        let detail = detail
            .split_whitespace()
            .map(|word| {
                if word.contains(['@', '?']) {
                    "[redacted]"
                } else {
                    word
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        let detail: String = detail.chars().take(512).collect();
        self.failure = format!("{}\n[{}] Error: {detail}", self.current, timestamp());
    }

    fn display_status(&self, state: i64) -> i64 {
        // A rejection also updates the server latency, which normally means "ready".
        if state > 0 && !self.failure.is_empty() {
            -1
        } else {
            state
        }
    }

    fn snapshot(&self) -> String {
        if self.failure.is_empty() {
            self.current.clone()
        } else {
            self.failure.clone()
        }
    }
}

pub(super) fn start(transport: &str) {
    LOG.lock().unwrap().start(transport);
}

pub(super) fn connected() {
    LOG.lock()
        .unwrap()
        .current
        .push_str(&format!("\n[{}] Connected", timestamp()));
}

pub(super) fn fail(reason: &str) {
    LOG.lock().unwrap().fail(reason);
}

pub(super) fn registered() {
    LOG.lock().unwrap().failure.clear();
}

pub(crate) fn display_status(state: i64) -> i64 {
    LOG.lock().unwrap().display_status(state)
}

pub(super) fn reset() {
    *LOG.lock().unwrap() = RegistrationLog::default();
}

pub(crate) fn snapshot() -> String {
    LOG.lock().unwrap().snapshot()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_preserves_last_failure_until_replaced() {
        let mut log = RegistrationLog::default();
        log.start("WSS");
        assert!(log.snapshot().contains("WSS"));
        log.fail("WebSocket error: HTTP error: 502 Bad Gateway");
        let failed = log.snapshot();
        assert!(failed.contains("502 Bad Gateway"));
        log.start("TCP");
        assert_eq!(log.snapshot(), failed);
        log.fail("Connection refused");
        let next = log.snapshot();
        assert!(next.contains("TCP"));
        assert!(next.contains("Connection refused"));
        assert!(!next.contains("502"));
    }

    #[test]
    fn rejected_registration_stays_clickable_despite_positive_latency() {
        start("WSS");
        connected();
        fail("NOT_DEPLOYED");
        assert_eq!(display_status(125), -1);
        assert!(snapshot().contains("NOT_DEPLOYED"));
        registered();
        assert_eq!(display_status(125), 125);
        assert!(!snapshot().contains("NOT_DEPLOYED"));
        reset();
        assert!(snapshot().is_empty());
    }

    #[test]
    fn copied_error_omits_url_secrets_and_extra_lines() {
        let mut log = RegistrationLog::default();
        log.start("WSS");
        log.fail("Failed https://name:secret@proxy/ /ws/id?token=secret\nCookie: secret");
        assert!(log.snapshot().contains("Failed"));
        assert!(!log.snapshot().contains("secret"));
    }
}

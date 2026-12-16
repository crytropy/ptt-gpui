use std::net::IpAddr;

const SET_BY_AGENTS_AND_CI: [&str; 3] = ["CLAUDECODE", "AI_AGENT", "CI"];

pub(crate) fn started_by_agent_or_ci() -> bool {
    SET_BY_AGENTS_AND_CI
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

pub(crate) fn is_this_machine(host: &str) -> bool {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::is_this_machine;

    #[test]
    fn only_loopback_addresses_are_this_machine() {
        for host in ["127.0.0.1", "[::1]"] {
            assert!(is_this_machine(host), "{host}");
        }
        for host in ["ws.ptt.cc", "localhost", "127.0.0.1.example", "192.0.2.1"] {
            assert!(!is_this_machine(host), "{host}");
        }
    }
}

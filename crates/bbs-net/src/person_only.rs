use std::net::IpAddr;

const SET_BY_AGENTS_AND_CI: [&str; 3] = ["CLAUDECODE", "AI_AGENT", "CI"];

pub(crate) fn started_by_agent_or_ci() -> bool {
    is_agent_or_ci(|name| std::env::var_os(name).is_some())
}

fn is_agent_or_ci(is_set: impl Fn(&str) -> bool) -> bool {
    SET_BY_AGENTS_AND_CI.into_iter().any(is_set)
}

pub(crate) fn is_this_machine(host: &str) -> bool {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .is_ok_and(|address| address.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::{is_agent_or_ci, is_this_machine};

    #[test]
    fn any_one_of_the_agent_and_ci_variables_is_enough() {
        for set_variable in ["CLAUDECODE", "AI_AGENT", "CI"] {
            assert!(
                is_agent_or_ci(|name| name == set_variable),
                "{set_variable}"
            );
        }
    }

    #[test]
    fn a_person_sets_none_of_the_agent_and_ci_variables() {
        assert!(!is_agent_or_ci(|_| false));
    }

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

use bbs_net::{Endpoint, EndpointError};

#[test]
fn ptt_default_site_is_encrypted_websocket() {
    let endpoint = Endpoint::ptt();
    assert_eq!(endpoint.url(), "wss://ws.ptt.cc/bbs");
    assert_eq!(endpoint.origin(), "https://term.ptt.cc");
}

#[test]
fn encrypted_url_is_accepted() {
    let endpoint =
        Endpoint::secure("wss://example.invalid/bbs", "https://example.invalid").unwrap();
    assert_eq!(endpoint.url(), "wss://example.invalid/bbs");
}

#[test]
fn unencrypted_url_is_refused_on_production_path() {
    assert_eq!(
        Endpoint::secure("ws://example.invalid/bbs", "https://example.invalid"),
        Err(EndpointError::NotEncrypted)
    );
    assert_eq!(
        Endpoint::secure("WS://example.invalid/bbs", "https://example.invalid"),
        Err(EndpointError::NotEncrypted)
    );
    assert_eq!(
        Endpoint::secure("https://example.invalid/bbs", "https://example.invalid"),
        Err(EndpointError::NotEncrypted)
    );
}

#[test]
fn unencrypted_url_needs_the_test_support_constructor() {
    let endpoint = Endpoint::insecure_for_tests("ws://127.0.0.1:1/bbs", "https://term.ptt.cc");
    assert_eq!(endpoint.url(), "ws://127.0.0.1:1/bbs");
}

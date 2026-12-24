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
fn a_url_too_short_to_hold_the_scheme_is_refused() {
    for url in ["", "wss", "wss:/中"] {
        assert_eq!(
            Endpoint::secure(url, ""),
            Err(EndpointError::NotEncrypted),
            "{url}"
        );
    }
}

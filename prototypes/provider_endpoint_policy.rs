//! Conservative HTTPS endpoint policy prototype, isolated from production.
//! Prototype only: move into tests/ and add url = "2" before running.
use url::Url;

fn endpoint(raw: &str) -> Result<Url, &'static str> {
    if raw.len() > 8192 || !raw.starts_with("https://")
        || raw.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace() || b == b'\\')
    { return Err("invalid endpoint syntax"); }
    let authority = raw[8..].split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') || authority.contains('%') {
        return Err("invalid authority");
    }
    let u = Url::parse(raw).map_err(|_| "invalid URL")?;
    if u.scheme() != "https" || u.host_str().is_none()
        || !u.username().is_empty() || u.password().is_some()
        || u.query().is_some() || u.fragment().is_some()
    { return Err("invalid endpoint"); }
    Ok(u)
}

#[test]
fn accepts_configured_https_endpoints() {
    for raw in ["https://mail.example.org/oauth/token", "https://mail.example.org:8443/oauth/token"] {
        assert!(endpoint(raw).is_ok());
    }
}

#[test]
fn rejects_ambiguous_or_unsafe_endpoints() {
    for raw in ["http://mail.example.org", "https:///mail.example.org",
        "https://user@mail.example.org", "https://@mail.example.org",
        "https://mail.example.org/token?x=1", "https://mail.example.org/#x",
        "https://mail.example.org\\token", "https://mail.example.org/\n",
        "https://%65xample.org/token", "https://", "https://mail.example.org:99999"] {
        assert!(endpoint(raw).is_err(), "unexpected acceptance: {raw:?}");
    }
}

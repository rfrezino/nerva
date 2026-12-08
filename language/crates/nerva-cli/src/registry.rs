//! Talking to a registry over HTTP(S): `nerva publish` and `nerva fetch`.
//! Shortcut: blocking requests, one at a time, no retries or caching; upgrade when registries get busy.
//! HTTPS trusts the bundled public roots, plus the PEM file named by `NERVA_CA_BUNDLE` (a private CA).
use sha2::{Digest, Sha256};
use std::io::Read;
use std::sync::{Arc, OnceLock};

pub(crate) mod semver;

pub(crate) fn base(args: &[String]) -> String {
    let url = args.iter().find_map(|a| a.strip_prefix("--registry=")).map(str::to_string).or_else(|| std::env::var("NERVA_REGISTRY").ok());
    format!("{}/api/v1", url.unwrap_or_else(|| "http://127.0.0.1:8080".into()).trim_end_matches('/'))
}

/// `owner.name@version`, or `owner.name@requirement` (the third part is whatever follows the first `@`).
pub(crate) fn parse_ref(r: &str) -> Option<(String, String, String)> {
    let (on, v) = r.split_once('@')?;
    let (o, n) = on.split_once('.')?;
    (!o.is_empty() && !n.is_empty() && !v.is_empty()).then(|| (o.into(), n.into(), v.into()))
}

#[allow(deprecated)] // the ring provider is the one the lock already carries; the replacement adds post-quantum groups we do not need
fn build_agent() -> Result<ureq::Agent, String> {
    let mut b = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30));
    if let Ok(path) = std::env::var("NERVA_CA_BUNDLE") {
        let bad = || format!("NERVA_CA_BUNDLE: cannot read {path}");
        let pem = std::fs::read(&path).map_err(|_| bad())?;
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let mut added = 0;
        for cert in rustls::pki_types::pem::PemObject::pem_slice_iter(&pem) {
            roots.add(cert.map_err(|_| bad())?).map_err(|_| bad())?;
            added += 1;
        }
        if added == 0 {
            return Err(bad());
        }
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        b = b.tls_config(Arc::new(config));
    }
    Ok(b.build())
}

fn agent() -> Result<&'static ureq::Agent, String> {
    static AGENT: OnceLock<Result<ureq::Agent, String>> = OnceLock::new();
    AGENT.get_or_init(build_agent).as_ref().map_err(Clone::clone)
}

fn failure(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let msg = resp.into_string().ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|j| j["error"].as_str().map(str::to_string)).unwrap_or_default();
            format!("registry answered {code}: {msg}")
        }
        e => {
            let text = e.to_string();
            let hint = if text.to_lowercase().contains("certificate") || text.to_lowercase().contains("tls") { " (set NERVA_CA_BUNDLE to trust a private CA)" } else { "" };
            format!("cannot reach the registry: {text}{hint}")
        }
    }
}

fn finish(r: Result<ureq::Response, ureq::Error>) -> Result<serde_json::Value, String> {
    let resp = r.map_err(failure)?;
    resp.into_string().map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| format!("bad answer from the registry: {e}")))
}

/// JSON GET; the token is sent when given.
pub(crate) fn get(url: &str, token: Option<&str>) -> Result<serde_json::Value, String> {
    let req = agent()?.get(url);
    finish(match token {
        Some(t) => req.set("Authorization", &format!("Bearer {t}")).call(),
        None => req.call(),
    })
}

const MAX_ARCHIVE: u64 = 32 << 20;

/// Raw GET of at most 32 MiB (an archive).
pub(crate) fn get_bytes(url: &str, token: Option<&str>) -> Result<Vec<u8>, String> {
    let req = agent()?.get(url);
    let resp = match token {
        Some(t) => req.set("Authorization", &format!("Bearer {t}")).call(),
        None => req.call(),
    }
    .map_err(failure)?;
    let mut out = vec![];
    resp.into_reader().take(MAX_ARCHIVE + 1).read_to_end(&mut out).map_err(|e| format!("cannot read the archive: {e}"))?;
    if out.len() as u64 > MAX_ARCHIVE {
        return Err("the archive is larger than 32 MiB".into());
    }
    Ok(out)
}

/// The token comes from the environment, never from an argument that lands in shell history.
pub(crate) fn post(url: &str, body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let token = std::env::var("NERVA_TOKEN").map_err(|_| "set NERVA_TOKEN to an API token".to_string())?;
    finish(agent()?.post(url).set("Authorization", &format!("Bearer {token}")).send_string(&body.to_string()))
}

/// The registry's checksum over `(path, content)` pairs.
pub(crate) fn checksum(files: &[(String, String)]) -> String {
    let mut sorted: Vec<&(String, String)> = files.iter().collect();
    sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let parts: Vec<String> = sorted.iter().map(|(p, c)| format!("{p}\u{1}{c}")).collect();
    hex::encode(Sha256::digest(parts.join("\u{2}").as_bytes()))
}

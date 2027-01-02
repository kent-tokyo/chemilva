//! The HTTPS client, with TLS in pure Rust.

use std::sync::Arc;

/// A `reqwest` client builder that trusts the Mozilla root certificates and
/// does its cryptography with graviola. Pass the client it builds to
/// [`crate::lookup_cas`] and [`crate::enrich_composition`].
///
/// This crate enables rustls in `reqwest` without a cryptography provider, so a
/// plain `reqwest::Client::new()` panics unless the application has a provider of
/// its own.
///
/// graviola runs on 64-bit x86 (most processors since about 2014) and 64-bit ARM
/// with the cryptography extensions.
pub fn http_client_builder() -> reqwest::ClientBuilder {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let tls =
        rustls::ClientConfig::builder_with_provider(Arc::new(rustls_graviola::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("graviola supports TLS 1.2 and 1.3")
            .with_root_certificates(roots)
            .with_no_client_auth();
    reqwest::Client::builder().use_preconfigured_tls(tls)
}

#[cfg(test)]
pub(crate) fn test_client() -> reqwest::Client {
    http_client_builder().build().unwrap()
}

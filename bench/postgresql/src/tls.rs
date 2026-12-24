//! TLS of the prototype of `protocol.rs`, through `rustls` and its provider
//! `aws-lc-rs`, those Prisme already ships with `reqwest`: the modes of
//! `docs/roadmaps/POSTGRESQL.md`, decision 11, the certificate of the
//! server checked against a certificate of authority, its name or not.

use std::path::Path;
use std::sync::Arc;

use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};

/// How a connection uses TLS, as `sslmode` of PostgreSQL names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// No TLS.
    Disable,
    /// TLS, the certificate of the server not checked.
    Require,
    /// TLS, the certificate checked against the authority, not its name.
    VerifyCa,
    /// TLS, the certificate and its name checked.
    VerifyFull,
}

/// Configuration of `rustls` for `mode`, the certificates of authority read
/// from `authority` (PEM); `None` for `Mode::Disable`.
pub fn config(mode: Mode, authority: Option<&Path>) -> Option<Arc<ClientConfig>> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut roots = RootCertStore::empty();
    if let Some(authority) = authority {
        for certificate in
            CertificateDer::pem_file_iter(authority).expect("certificate of authority")
        {
            roots.add(certificate.expect("certificate")).expect("root");
        }
    }
    let builder = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .expect("protocol versions");
    let config = match mode {
        Mode::Disable => return None,
        Mode::VerifyFull => builder.with_root_certificates(roots).with_no_client_auth(),
        Mode::Require | Mode::VerifyCa => {
            let checked = (mode == Mode::VerifyCa).then(|| {
                WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
                    .build()
                    .expect("verifier")
            });
            builder
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(Lenient { checked, provider }))
                .with_no_client_auth()
        }
    };
    Some(Arc::new(config))
}

/// Verifier of the modes `require` (nothing checked but the signatures of
/// the handshake) and `verify-ca` (the chain checked, not the name).
#[derive(Debug)]
struct Lenient {
    /// Verifier of the chain, for `verify-ca`.
    checked: Option<Arc<WebPkiServerVerifier>>,
    /// Provider whose algorithms check the signatures.
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for Lenient {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let Some(checked) = &self.checked else {
            return Ok(ServerCertVerified::assertion());
        };
        match checked.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
        {
            Err(Error::InvalidCertificate(
                CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
            )) => Ok(ServerCertVerified::assertion()),
            other => other,
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            certificate,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            certificate,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

//! A configured SHA-256 digest identifies the exact DER leaf, not its issuer or SPKI.
use hbb_common::{
    bail,
    sha2::{Digest, Sha256},
    ResultType,
};
use rustls::{
    client::{
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        verify_server_name,
    },
    crypto::{self, WebPkiSupportedAlgorithms},
    pki_types::{CertificateDer, ServerName, UnixTime},
    server::ParsedCertificate,
    CertificateError, ClientConfig, DigitallySignedStruct, Error, SignatureScheme,
};
use std::{convert::TryFrom, sync::Arc};
use x509_parser::{parse_x509_certificate, time::ASN1Time};

fn parse(value: &str) -> ResultType<[u8; 32]> {
    let value = value.trim();
    if value.contains(':') && (value.len() != 95 || value.split(':').any(|pair| pair.len() != 2)) {
        bail!("Invalid SHA-256 TLS certificate fingerprint");
    }
    let mut digest = [0; 32];
    hex::decode_to_slice(value.replace(':', ""), &mut digest)?;
    Ok(digest)
}

pub(super) fn config(value: &str) -> ResultType<ClientConfig> {
    let provider = crypto::ring::default_provider();
    let verifier = PinnedLeaf {
        digest: parse(value)?,
        algorithms: provider.signature_verification_algorithms,
    };
    Ok(ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth())
}

#[derive(Debug)]
struct PinnedLeaf {
    digest: [u8; 32],
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for PinnedLeaf {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        _chain: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        _ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if Sha256::digest(leaf.as_ref())[..] != self.digest {
            return Err(Error::General(
                "WSS certificate fingerprint mismatch".into(),
            ));
        }
        // The pin replaces CA trust only. Keep checking SAN, validity and the
        // TLS handshake signatures (proof of possession of the private key).
        verify_server_name(&ParsedCertificate::try_from(leaf)?, name)?;
        let malformed = || Error::InvalidCertificate(CertificateError::BadEncoding);
        let (_, cert) = parse_x509_certificate(leaf.as_ref()).map_err(|_| malformed())?;
        let now = ASN1Time::from_timestamp(now.as_secs() as i64).map_err(|_| malformed())?;
        if now < cert.validity().not_before {
            return Err(CertificateError::NotValidYet.into());
        }
        if now > cert.validity().not_after {
            return Err(CertificateError::Expired.into());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        crypto::verify_tls12_signature(message, cert, signature, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        crypto::verify_tls13_signature(message, cert, signature, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_complete_sha256_fingerprints() {
        assert_eq!(parse(&"ab".repeat(32)).unwrap(), [0xab; 32]);
        assert_eq!(parse(&["Ab"; 32].join(":")).unwrap(), [0xab; 32]);
        for invalid in [
            "",
            "gg",
            "ab:",
            &"1".repeat(63),
            &"x".repeat(64),
            &"1".repeat(65),
            &["ABCD"; 16].join(":"),
        ] {
            assert!(parse(invalid).is_err());
        }
    }
}

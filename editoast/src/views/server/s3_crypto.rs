use hmac::HmacReset;
use hmac::KeyInit as _;
use hmac::Mac as _;
use object_store::Error;
use object_store::client::CryptoProvider;
use object_store::client::DigestAlgorithm;
use object_store::client::DigestContext;
use object_store::client::HmacContext;
use object_store::client::Signer;
use object_store::client::SigningAlgorithm;
use sha2::Digest as _;
use sha2::Sha256;
use sha2::digest::Output;

type HmacSha256 = HmacReset<Sha256>;

#[derive(Debug)]
pub(super) struct S3CryptoProvider;

impl CryptoProvider for S3CryptoProvider {
    fn digest(&self, algorithm: DigestAlgorithm) -> object_store::Result<Box<dyn DigestContext>> {
        if algorithm != DigestAlgorithm::Sha256 {
            return Err(Error::NotSupported {
                source: format!("Unsupported S3 digest algorithm: {algorithm:?}").into(),
            });
        }
        Ok(Box::new(Sha256Digest {
            state: Sha256::new(),
            output: Output::<Sha256>::default(),
        }))
    }

    fn hmac(
        &self,
        algorithm: DigestAlgorithm,
        secret: &[u8],
    ) -> object_store::Result<Box<dyn HmacContext>> {
        if algorithm != DigestAlgorithm::Sha256 {
            return Err(Error::NotSupported {
                source: format!("Unsupported S3 HMAC algorithm: {algorithm:?}").into(),
            });
        }
        let state = HmacSha256::new_from_slice(secret).map_err(|source| Error::Generic {
            store: "S3",
            source: Box::new(source),
        })?;
        Ok(Box::new(Sha256Hmac {
            state,
            output: Output::<HmacSha256>::default(),
        }))
    }

    fn sign(
        &self,
        algorithm: SigningAlgorithm,
        _pem: &[u8],
    ) -> object_store::Result<Box<dyn Signer>> {
        // S3 uses HMAC-SHA256 for SigV4 and does not sign with a private key.
        Err(Error::NotSupported {
            source: format!("Unsupported S3 signing algorithm: {algorithm:?}").into(),
        })
    }
}

struct Sha256Digest {
    state: Sha256,
    output: Output<Sha256>,
}

impl DigestContext for Sha256Digest {
    fn update(&mut self, data: &[u8]) {
        self.state.update(data);
    }

    fn finish(&mut self) -> object_store::Result<&[u8]> {
        self.state.finalize_into_reset(&mut self.output);
        Ok(&self.output)
    }
}

struct Sha256Hmac {
    state: HmacSha256,
    output: Output<HmacSha256>,
}

impl HmacContext for Sha256Hmac {
    fn update(&mut self, data: &[u8]) {
        self.state.update(data);
    }

    fn finish(&mut self) -> object_store::Result<&[u8]> {
        self.output = self.state.finalize_reset().into_bytes();
        Ok(&self.output)
    }
}

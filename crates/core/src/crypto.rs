use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::{Error, Result};

const NONCE: usize = 24;
const VERSION: u8 = 1;

#[derive(Zeroize, ZeroizeOnDrop)]
pub struct Key([u8; 32]);

impl From<[u8; 32]> for Key {
    fn from(k: [u8; 32]) -> Self {
        Self(k)
    }
}
impl Key {
    pub fn random() -> Self {
        let mut k = [0; 32];
        getrandom::fill(&mut k).expect("the OS random source must work");
        Self(k)
    }
    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

pub struct Vault(XChaCha20Poly1305);

impl Vault {
    pub fn new(key: &Key) -> Self {
        Self(XChaCha20Poly1305::new_from_slice(&key.0).expect("the key is 32 bytes"))
    }

    /// `place` ties the blob to its row, so records cannot be swapped around in the file.
    pub fn seal(&self, place: &str, plain: &[u8]) -> Vec<u8> {
        let mut nonce = [0; NONCE];
        getrandom::fill(&mut nonce).expect("the OS random source must work");
        let sealed = self
            .0
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: plain,
                    aad: place.as_bytes(),
                },
            )
            .expect("the record fits in memory");
        [&[VERSION][..], &nonce, &sealed].concat()
    }

    pub fn open(&self, place: &str, blob: &[u8]) -> Result<Vec<u8>> {
        if blob.len() < 1 + NONCE || blob[0] != VERSION {
            return Err(Error::Damaged);
        }
        let nonce: [u8; NONCE] = blob[1..=NONCE].try_into().map_err(|_| Error::Damaged)?;
        self.0
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &blob[1 + NONCE..],
                    aad: place.as_bytes(),
                },
            )
            .map_err(|_| Error::Damaged)
    }
}

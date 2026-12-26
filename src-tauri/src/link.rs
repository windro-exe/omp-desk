//! The sealed WebSocket both the window and the phone talk through.
//!
//! Client and server swap random halves in the clear, then derive a fresh key from them and the
//! pairing key. The pairing key itself never crosses the wire, and a peer without it can neither
//! read nor produce a single frame.
use crypto_secretbox::{KeyInit, Nonce, XSalsa20Poly1305, aead::Aead};
use sha2::{Digest, Sha512};

pub type Key = [u8; 32];

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("system randomness");
    b
}

const TO_CLIENT: u8 = 1;
const TO_SERVER: u8 = 2;

pub struct Sealer(XSalsa20Poly1305, u64);
pub struct Opener(XSalsa20Poly1305, u64);

pub fn channel(key: &Key, client: &[u8], server: &[u8]) -> (Sealer, Opener) {
    let hash = Sha512::new().chain_update(key).chain_update(client).chain_update(server).finalize();
    let cipher = XSalsa20Poly1305::new_from_slice(&hash[..32]).expect("32 bytes");
    (Sealer(cipher.clone(), 0), Opener(cipher, 0))
}

/// Direction and counter, so no nonce repeats and replayed or reordered frames fail to open.
fn nonce(direction: u8, counter: &mut u64) -> Nonce {
    let mut n = [0; 24];
    n[0] = direction;
    n[16..].copy_from_slice(&counter.to_be_bytes());
    *counter += 1;
    n.into()
}

impl Sealer {
    pub fn seal(&mut self, data: &[u8]) -> Vec<u8> {
        self.0.encrypt(&nonce(TO_CLIENT, &mut self.1), data).expect("in-memory encryption")
    }
}

impl Opener {
    pub fn open(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        self.0.decrypt(&nonce(TO_SERVER, &mut self.1), data).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_replay_and_wrong_key() {
        let (c, s) = ([1; 16], [2; 16]);
        let (_, mut open) = channel(&[7; 32], &c, &s);
        let client = |key: &Key, n: u64| {
            let (seal, _) = channel(key, &c, &s);
            seal.0.encrypt(&nonce(TO_SERVER, &mut { n }), &b"hi"[..]).unwrap()
        };
        let first = client(&[7; 32], 0);
        assert_eq!(open.open(&first).unwrap(), b"hi");
        assert!(open.open(&first).is_none());
        let (_, mut open) = channel(&[7; 32], &c, &s);
        assert!(open.open(&client(&[8; 32], 0)).is_none());
    }
}

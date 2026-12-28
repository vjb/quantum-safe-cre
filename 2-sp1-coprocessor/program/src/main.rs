#![no_main]
sp1_zkvm::entrypoint!(main);

use sp1_pqc_verifier::{verify_and_encode_intent, SignedTransferIntent};

pub fn main() {
    let intent = sp1_zkvm::io::read::<SignedTransferIntent>();
    let public_values = verify_and_encode_intent(&intent)
        .expect("CRYSTALS-Dilithium3 verification or authorization validation failed");
    sp1_zkvm::io::commit_slice(&public_values);
}

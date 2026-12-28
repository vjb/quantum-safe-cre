use pqc_dilithium::Keypair;
use sp1_pqc_verifier::{
    hash_public_key, validate_authorization, SignedTransferIntent, TransferAuthorization,
    VerifyError,
};

/// Signs domain-bound transfer authorizations using NIST Round-3 CRYSTALS-Dilithium Mode 3
/// (`pqc_dilithium 0.2`, 1,952-byte public key, 3,293-byte signature).
pub struct IntentSigner {
    keypair: Keypair,
}

impl Default for IntentSigner {
    fn default() -> Self {
        Self::new()
    }
}

impl IntentSigner {
    pub fn new() -> Self {
        Self {
            keypair: Keypair::generate(),
        }
    }

    pub fn public_key_bytes(&self) -> &[u8] {
        &self.keypair.public
    }

    pub fn public_key_hex(&self) -> String {
        hex::encode(self.keypair.public)
    }

    /// Returns the `0x`-prefixed `bytes32` Keccak-256 hash of the 1,952-byte Dilithium3 public key,
    /// matching `signerPubKeyHash` stored in `QuantumVault.sol`.
    pub fn public_key_hash_hex(&self) -> String {
        let digest = hash_public_key(&self.keypair.public).expect("valid Dilithium3 key length");
        format!("0x{}", hex::encode(digest.as_slice()))
    }

    /// Validates all domain fields of `authorization` and signs its canonical domain-separated preimage.
    pub fn sign_authorization(
        &self,
        authorization: &TransferAuthorization,
    ) -> Result<SignedTransferIntent, VerifyError> {
        let validated = validate_authorization(authorization)?;
        let signing_bytes = validated.canonical_signing_bytes();
        let signature = self.keypair.sign(&signing_bytes);

        Ok(SignedTransferIntent {
            authorization: authorization.clone(),
            public_key_hex: self.public_key_hex(),
            signature_hex: hex::encode(signature),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sp1_pqc_verifier::{
        verify_and_encode_intent, DILITHIUM_PUBLIC_KEY_BYTES, DILITHIUM_SIGNATURE_BYTES,
        PUBLIC_VALUES_ABI_BYTES,
    };

    fn sample_auth() -> TransferAuthorization {
        TransferAuthorization {
            recipient: "0x2222222222222222222222222222222222222222".to_string(),
            amount_wei: "1000000000000000000".to_string(),
            chain_id: 84532,
            vault: "0x1111111111111111111111111111111111111111".to_string(),
            nonce: 1,
        }
    }

    #[test]
    fn test_client_sign_and_guest_verify_roundtrip() {
        let signer = IntentSigner::new();
        assert_eq!(signer.public_key_bytes().len(), DILITHIUM_PUBLIC_KEY_BYTES);

        let signed = signer
            .sign_authorization(&sample_auth())
            .expect("valid authorization should sign");
        assert_eq!(signed.signature_hex.len(), DILITHIUM_SIGNATURE_BYTES * 2);

        let encoded_pv =
            verify_and_encode_intent(&signed).expect("guest verifier must accept client signature");
        assert_eq!(encoded_pv.len(), PUBLIC_VALUES_ABI_BYTES);

        // First 32 bytes of publicValues must equal signerPubKeyHash
        let expected_hash_hex = signer.public_key_hash_hex();
        assert_eq!(
            format!("0x{}", hex::encode(&encoded_pv[..32])),
            expected_hash_hex
        );
    }

    #[test]
    fn test_client_refuses_to_sign_invalid_or_zero_amount() {
        let signer = IntentSigner::new();

        let mut bad = sample_auth();
        bad.amount_wei = "0".to_string();
        assert_eq!(signer.sign_authorization(&bad), Err(VerifyError::ZeroAmount));

        bad.amount_wei = "10 USDC".to_string();
        assert_eq!(
            signer.sign_authorization(&bad),
            Err(VerifyError::InvalidAmountFormat)
        );
    }
}

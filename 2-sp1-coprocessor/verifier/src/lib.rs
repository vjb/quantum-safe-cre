#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use alloy_primitives::{keccak256, Address, B256, U256};
use alloy_sol_types::{sol, SolType};
use core::fmt;
use serde::{Deserialize, Serialize};

/// Exact public-key length for `pqc_dilithium 0.2` in its default Mode 3 configuration:
/// NIST Round-3 CRYSTALS-Dilithium3 (1,952 bytes).
///
/// Note: `pqc_dilithium 0.2` implements NIST Round-3 CRYSTALS-Dilithium3 (32-byte commitment hash,
/// 3,293-byte signatures, no FIPS 204 context-string prefix), NOT final NIST FIPS 204 ML-DSA-65
/// (which uses a 48-byte commitment hash and 3,309-byte signatures).
pub const DILITHIUM_PUBLIC_KEY_BYTES: usize = pqc_dilithium::PUBLICKEYBYTES;

/// Exact detached signature length for `pqc_dilithium 0.2` default Mode 3 (3,293 bytes).
pub const DILITHIUM_SIGNATURE_BYTES: usize = pqc_dilithium::SIGNBYTES;

/// Exact ABI-encoded byte length of `(bytes32, address, uint256, uint256, address, uint256)`.
pub const PUBLIC_VALUES_ABI_BYTES: usize = 192;

/// Domain-separation prefix prepended to the 160-byte ABI-encoded authorization preimage prior to signing.
pub const DOMAIN_SEPARATOR: &[u8] = b"QUANTUM_SAFE_CRE_V1_TRANSFER";

sol! {
    /// Canonical domain-bound fields signed by the Dilithium keypair after `DOMAIN_SEPARATOR`.
    struct AuthorizationPreimage {
        address recipient;
        uint256 amount;
        uint256 chainId;
        address vault;
        uint256 nonce;
    }

    /// Public values committed by the SP1 RISC-V guest and decoded on-chain by `QuantumVault.executeTransfer`:
    /// `abi.decode(publicValues, (bytes32, address, uint256, uint256, address, uint256))`.
    struct CommittedPublicValues {
        bytes32 pubKeyHash;
        address recipient;
        uint256 amount;
        uint256 chainId;
        address vault;
        uint256 nonce;
    }
}

/// Canonical transfer authorization bound to recipient, exact wei amount, chain ID, vault contract, and nonce.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct TransferAuthorization {
    /// Destination EVM address as a `0x`-prefixed 40-hex-character string (20 bytes, non-zero).
    pub recipient: String,
    /// Exact integer transfer amount in wei as a base-10 string (must parse to `uint256 > 0`).
    pub amount_wei: String,
    /// Target EVM chain ID (`block.chainid`, must be `> 0`).
    pub chain_id: u64,
    /// Authorizing `QuantumVault` contract address as a `0x`-prefixed 40-hex-character string (20 bytes, non-zero).
    pub vault: String,
    /// One-time replay-protection nonce.
    pub nonce: u64,
}

/// Serialized transfer authorization paired with a CRYSTALS-Dilithium3 public key and detached signature.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SignedTransferIntent {
    pub authorization: TransferAuthorization,
    /// Hex-encoded 1,952-byte CRYSTALS-Dilithium3 public key (with or without `0x` prefix).
    pub public_key_hex: String,
    /// Hex-encoded 3,293-byte CRYSTALS-Dilithium3 signature over the canonical domain-separated authorization bytes.
    pub signature_hex: String,
}

/// Validated, strongly typed authorization fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAuthorization {
    pub recipient: Address,
    pub amount: U256,
    pub chain_id: U256,
    pub vault: Address,
    pub nonce: U256,
}

/// Verification and parsing errors rejected inside both the client and the SP1 guest program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    InvalidAddressFormat(&'static str),
    ZeroAddress(&'static str),
    InvalidAmountFormat,
    ZeroAmount,
    InvalidChainId,
    InvalidHex(&'static str),
    InvalidPublicKeyLength(usize),
    InvalidSignatureLength(usize),
    SignatureVerificationFailed,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VerifyError::InvalidAddressFormat(field) => {
                write!(f, "{field} must be a 0x-prefixed 40-character hex EVM address")
            }
            VerifyError::ZeroAddress(field) => write!(f, "{field} must not be the zero address"),
            VerifyError::InvalidAmountFormat => {
                write!(f, "amount_wei must be a valid base-10 unsigned uint256 integer")
            }
            VerifyError::ZeroAmount => write!(f, "amount_wei must be greater than zero"),
            VerifyError::InvalidChainId => write!(f, "chain_id must be greater than zero"),
            VerifyError::InvalidHex(field) => write!(f, "{field} contains invalid hexadecimal characters"),
            VerifyError::InvalidPublicKeyLength(actual) => write!(
                f,
                "invalid Dilithium3 public key length: expected {DILITHIUM_PUBLIC_KEY_BYTES} bytes, got {actual}"
            ),
            VerifyError::InvalidSignatureLength(actual) => write!(
                f,
                "invalid Dilithium3 signature length: expected {DILITHIUM_SIGNATURE_BYTES} bytes, got {actual}"
            ),
            VerifyError::SignatureVerificationFailed => {
                write!(f, "CRYSTALS-Dilithium3 signature verification failed")
            }
        }
    }
}

fn strip_0x(input: &str) -> Option<&str> {
    input.strip_prefix("0x").or_else(|| input.strip_prefix("0X"))
}

/// Parses a strict `0x`-prefixed 20-byte EVM address and rejects `address(0)`.
pub fn parse_evm_address(raw: &str, field: &'static str) -> Result<Address, VerifyError> {
    let hex_body = strip_0x(raw).ok_or(VerifyError::InvalidAddressFormat(field))?;
    if hex_body.len() != 40 {
        return Err(VerifyError::InvalidAddressFormat(field));
    }
    let decoded = hex::decode(hex_body).map_err(|_| VerifyError::InvalidAddressFormat(field))?;
    let mut bytes = [0u8; 20];
    bytes.copy_from_slice(&decoded);
    if bytes == [0u8; 20] {
        return Err(VerifyError::ZeroAddress(field));
    }
    Ok(Address::from(bytes))
}

/// Parses a strict base-10 integer string into `U256` wei with zero fallback defaults, rejecting `0`.
pub fn parse_wei_amount(raw: &str) -> Result<U256, VerifyError> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(VerifyError::InvalidAmountFormat);
    }
    let amount = U256::from_str_radix(raw, 10).map_err(|_| VerifyError::InvalidAmountFormat)?;
    if amount == U256::ZERO {
        return Err(VerifyError::ZeroAmount);
    }
    Ok(amount)
}

/// Validates every field of a [`TransferAuthorization`] without fallback defaults.
pub fn validate_authorization(auth: &TransferAuthorization) -> Result<ValidatedAuthorization, VerifyError> {
    let recipient = parse_evm_address(&auth.recipient, "recipient")?;
    let vault = parse_evm_address(&auth.vault, "vault")?;
    let amount = parse_wei_amount(&auth.amount_wei)?;
    if auth.chain_id == 0 {
        return Err(VerifyError::InvalidChainId);
    }

    Ok(ValidatedAuthorization {
        recipient,
        amount,
        chain_id: U256::from(auth.chain_id),
        vault,
        nonce: U256::from(auth.nonce),
    })
}

impl ValidatedAuthorization {
    /// Produces the 188-byte canonical domain-separated message signed by the Dilithium keypair:
    /// `DOMAIN_SEPARATOR (28 bytes) || abi.encode(recipient, amount, chainId, vault, nonce) (160 bytes)`.
    pub fn canonical_signing_bytes(&self) -> Vec<u8> {
        let preimage = AuthorizationPreimage {
            recipient: self.recipient,
            amount: self.amount,
            chainId: self.chain_id,
            vault: self.vault,
            nonce: self.nonce,
        };
        let encoded_fields = AuthorizationPreimage::abi_encode(&preimage);
        let mut msg = Vec::with_capacity(DOMAIN_SEPARATOR.len() + encoded_fields.len());
        msg.extend_from_slice(DOMAIN_SEPARATOR);
        msg.extend_from_slice(&encoded_fields);
        msg
    }
}

/// Computes `keccak256(public_key_bytes)` for a validated 1,952-byte CRYSTALS-Dilithium3 public key.
pub fn hash_public_key(public_key_bytes: &[u8]) -> Result<B256, VerifyError> {
    if public_key_bytes.len() != DILITHIUM_PUBLIC_KEY_BYTES {
        return Err(VerifyError::InvalidPublicKeyLength(public_key_bytes.len()));
    }
    Ok(keccak256(public_key_bytes))
}

/// Encodes the 6-tuple `(pubKeyHash, recipient, amount, chainId, vault, nonce)` into 192 Solidity ABI bytes.
pub fn encode_public_values(pub_key_hash: B256, auth: &ValidatedAuthorization) -> Vec<u8> {
    let values = CommittedPublicValues {
        pubKeyHash: pub_key_hash,
        recipient: auth.recipient,
        amount: auth.amount,
        chainId: auth.chain_id,
        vault: auth.vault,
        nonce: auth.nonce,
    };
    let encoded = CommittedPublicValues::abi_encode(&values);
    debug_assert_eq!(encoded.len(), PUBLIC_VALUES_ABI_BYTES);
    encoded
}

fn decode_hex_allow_prefix(raw: &str, field: &'static str) -> Result<Vec<u8>, VerifyError> {
    let clean = strip_0x(raw).unwrap_or(raw);
    hex::decode(clean).map_err(|_| VerifyError::InvalidHex(field))
}

/// Verifies a [`SignedTransferIntent`] and returns the 192-byte Solidity ABI-encoded public values
/// committed by the SP1 guest program.
pub fn verify_and_encode_intent(intent: &SignedTransferIntent) -> Result<Vec<u8>, VerifyError> {
    let validated = validate_authorization(&intent.authorization)?;

    let public_key_bytes = decode_hex_allow_prefix(&intent.public_key_hex, "public_key_hex")?;
    if public_key_bytes.len() != DILITHIUM_PUBLIC_KEY_BYTES {
        return Err(VerifyError::InvalidPublicKeyLength(public_key_bytes.len()));
    }

    let signature_bytes = decode_hex_allow_prefix(&intent.signature_hex, "signature_hex")?;
    if signature_bytes.len() != DILITHIUM_SIGNATURE_BYTES {
        return Err(VerifyError::InvalidSignatureLength(signature_bytes.len()));
    }

    let signing_bytes = validated.canonical_signing_bytes();
    pqc_dilithium::verify(&signature_bytes, &signing_bytes, &public_key_bytes)
        .map_err(|_| VerifyError::SignatureVerificationFailed)?;

    let pub_key_hash = hash_public_key(&public_key_bytes)?;
    Ok(encode_public_values(pub_key_hash, &validated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pqc_dilithium::Keypair;

    fn sample_authorization() -> TransferAuthorization {
        TransferAuthorization {
            recipient: String::from("0x2222222222222222222222222222222222222222"),
            amount_wei: String::from("250000000000000000"),
            chain_id: 84532,
            vault: String::from("0x1111111111111111111111111111111111111111"),
            nonce: 7,
        }
    }

    fn sign_test_intent(keypair: &Keypair, auth: &TransferAuthorization) -> SignedTransferIntent {
        let validated = validate_authorization(auth).expect("valid test authorization");
        let signing_bytes = validated.canonical_signing_bytes();
        let sig = keypair.sign(&signing_bytes);
        SignedTransferIntent {
            authorization: auth.clone(),
            public_key_hex: hex::encode(keypair.public),
            signature_hex: hex::encode(sig),
        }
    }

    #[test]
    fn test_dilithium_round3_mode3_parameter_constants() {
        // Verify exact NIST Round-3 CRYSTALS-Dilithium3 byte sizes (distinct from FIPS 204 ML-DSA-65's 3309B sig).
        assert_eq!(DILITHIUM_PUBLIC_KEY_BYTES, 1952);
        assert_eq!(DILITHIUM_SIGNATURE_BYTES, 3293);
        assert_eq!(pqc_dilithium::SECRETKEYBYTES, 4000);
    }

    #[test]
    fn test_cross_language_abi_vector_matches_solidity() {
        // Exact 192-byte hex vector shared with `QuantumVault.t.sol::testCrossLanguageRustPublicValuesMatchSolidityAbi`.
        let expected_hex = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\
0000000000000000000000002222222222222222222222222222222222222222\
00000000000000000000000000000000000000000000000003782dace9d90000\
0000000000000000000000000000000000000000000000000000000000014a34\
0000000000000000000000001111111111111111111111111111111111111111\
0000000000000000000000000000000000000000000000000000000000000007";

        let auth = validate_authorization(&sample_authorization()).unwrap();
        let pub_key_hash_bytes =
            hex::decode("9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08").unwrap();
        let pub_key_hash = B256::from_slice(&pub_key_hash_bytes);

        let encoded = encode_public_values(pub_key_hash, &auth);
        assert_eq!(encoded.len(), 192);
        assert_eq!(hex::encode(&encoded), expected_hex);
    }

    #[test]
    fn test_valid_signature_verifies_and_commits_bound_public_values() {
        let keypair = Keypair::generate();
        let auth = sample_authorization();
        let intent = sign_test_intent(&keypair, &auth);

        let public_values = verify_and_encode_intent(&intent).expect("valid signature must verify");
        assert_eq!(public_values.len(), 192);

        let decoded = CommittedPublicValues::abi_decode(&public_values, true)
            .expect("ABI decoding must succeed");
        assert_eq!(decoded.pubKeyHash, keccak256(keypair.public));
        assert_eq!(
            decoded.recipient,
            parse_evm_address("0x2222222222222222222222222222222222222222", "recipient").unwrap()
        );
        assert_eq!(decoded.amount, U256::from(250_000_000_000_000_000u64));
        assert_eq!(decoded.chainId, U256::from(84532u64));
        assert_eq!(
            decoded.vault,
            parse_evm_address("0x1111111111111111111111111111111111111111", "vault").unwrap()
        );
        assert_eq!(decoded.nonce, U256::from(7u64));
    }

    #[test]
    fn test_forged_signature_and_wrong_public_key_rejected() {
        let signer = Keypair::generate();
        let other = Keypair::generate();
        let auth = sample_authorization();
        let mut intent = sign_test_intent(&signer, &auth);

        // Wrong public key fails signature verification
        let mut wrong_pk_intent = intent.clone();
        wrong_pk_intent.public_key_hex = hex::encode(other.public);
        assert_eq!(
            verify_and_encode_intent(&wrong_pk_intent),
            Err(VerifyError::SignatureVerificationFailed)
        );

        // Single bit flip in signature fails verification
        let mut sig_bytes = hex::decode(&intent.signature_hex).unwrap();
        sig_bytes[100] ^= 0x01;
        intent.signature_hex = hex::encode(sig_bytes);
        assert_eq!(
            verify_and_encode_intent(&intent),
            Err(VerifyError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn test_tampered_amount_recipient_chain_vault_or_nonce_rejected() {
        let keypair = Keypair::generate();
        let base_intent = sign_test_intent(&keypair, &sample_authorization());

        // 1. Tampered amount
        let mut tampered_amount = base_intent.clone();
        tampered_amount.authorization.amount_wei = String::from("500000000000000000");
        assert_eq!(
            verify_and_encode_intent(&tampered_amount),
            Err(VerifyError::SignatureVerificationFailed)
        );

        // 2. Tampered recipient
        let mut tampered_recipient = base_intent.clone();
        tampered_recipient.authorization.recipient =
            String::from("0x3333333333333333333333333333333333333333");
        assert_eq!(
            verify_and_encode_intent(&tampered_recipient),
            Err(VerifyError::SignatureVerificationFailed)
        );

        // 3. Tampered chain_id
        let mut tampered_chain = base_intent.clone();
        tampered_chain.authorization.chain_id = 421614;
        assert_eq!(
            verify_and_encode_intent(&tampered_chain),
            Err(VerifyError::SignatureVerificationFailed)
        );

        // 4. Tampered vault contract address
        let mut tampered_vault = base_intent.clone();
        tampered_vault.authorization.vault =
            String::from("0x4444444444444444444444444444444444444444");
        assert_eq!(
            verify_and_encode_intent(&tampered_vault),
            Err(VerifyError::SignatureVerificationFailed)
        );

        // 5. Tampered nonce
        let mut tampered_nonce = base_intent;
        tampered_nonce.authorization.nonce = 8;
        assert_eq!(
            verify_and_encode_intent(&tampered_nonce),
            Err(VerifyError::SignatureVerificationFailed)
        );
    }

    #[test]
    fn test_unreadable_or_zero_amount_rejected_without_fallback() {
        let keypair = Keypair::generate();
        let valid_intent = sign_test_intent(&keypair, &sample_authorization());

        for bad_amount in ["", "ten", "10 USDC", "10.5", "-100", "+100", " 100 ", "0x10"] {
            let mut bad = valid_intent.clone();
            bad.authorization.amount_wei = String::from(bad_amount);
            assert_eq!(
                verify_and_encode_intent(&bad),
                Err(VerifyError::InvalidAmountFormat),
                "expected InvalidAmountFormat for {bad_amount:?}"
            );
        }

        // Overflow > uint256::MAX (2^256)
        let mut overflow = valid_intent.clone();
        overflow.authorization.amount_wei = String::from(
            "115792089237316195423570985008687907853269984665640564039457584007913129639936",
        );
        assert_eq!(
            verify_and_encode_intent(&overflow),
            Err(VerifyError::InvalidAmountFormat)
        );

        // Zero amount
        for zero_str in ["0", "0000"] {
            let mut zero = valid_intent.clone();
            zero.authorization.amount_wei = String::from(zero_str);
            assert_eq!(
                verify_and_encode_intent(&zero),
                Err(VerifyError::ZeroAmount)
            );
        }
    }

    #[test]
    fn test_malformed_addresses_zero_addresses_and_invalid_lengths_rejected() {
        let keypair = Keypair::generate();
        let valid_intent = sign_test_intent(&keypair, &sample_authorization());

        // Malformed recipient (missing 0x, wrong length, bad hex)
        for bad_addr in [
            "2222222222222222222222222222222222222222",
            "0x2222",
            "0xZZZZ222222222222222222222222222222222222",
        ] {
            let mut bad = valid_intent.clone();
            bad.authorization.recipient = String::from(bad_addr);
            assert_eq!(
                verify_and_encode_intent(&bad),
                Err(VerifyError::InvalidAddressFormat("recipient"))
            );
        }

        // Zero recipient
        let mut zero_recipient = valid_intent.clone();
        zero_recipient.authorization.recipient =
            String::from("0x0000000000000000000000000000000000000000");
        assert_eq!(
            verify_and_encode_intent(&zero_recipient),
            Err(VerifyError::ZeroAddress("recipient"))
        );

        // Zero vault
        let mut zero_vault = valid_intent.clone();
        zero_vault.authorization.vault =
            String::from("0x0000000000000000000000000000000000000000");
        assert_eq!(
            verify_and_encode_intent(&zero_vault),
            Err(VerifyError::ZeroAddress("vault"))
        );

        // Zero chain_id
        let mut zero_chain = valid_intent.clone();
        zero_chain.authorization.chain_id = 0;
        assert_eq!(
            verify_and_encode_intent(&zero_chain),
            Err(VerifyError::InvalidChainId)
        );

        // Truncated public key and signature
        let mut short_pk = valid_intent.clone();
        short_pk.public_key_hex = String::from("abcd");
        assert_eq!(
            verify_and_encode_intent(&short_pk),
            Err(VerifyError::InvalidPublicKeyLength(2))
        );

        let mut short_sig = valid_intent;
        short_sig.signature_hex = String::from("deadbeef");
        assert_eq!(
            verify_and_encode_intent(&short_sig),
            Err(VerifyError::InvalidSignatureLength(4))
        );
    }
}

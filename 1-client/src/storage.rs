use crate::models::SignedTransferIntent;
use std::fs;
use std::io;
use std::path::Path;

pub fn export_intent_to_file(payload: &SignedTransferIntent, filepath: &Path) -> io::Result<()> {
    let serialized = serde_json::to_string_pretty(payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(filepath, serialized)
}

pub fn load_intent_from_file(filepath: &Path) -> io::Result<SignedTransferIntent> {
    let raw = fs::read_to_string(filepath)?;
    serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::IntentSigner;
    use crate::models::TransferAuthorization;
    use sp1_pqc_verifier::verify_and_encode_intent;
    use tempfile::tempdir;

    #[test]
    fn test_intent_export_import_and_verify() {
        let dir = tempdir().unwrap();
        let filepath = dir.path().join("intent.json");

        let signer = IntentSigner::new();
        let auth = TransferAuthorization {
            recipient: "0x2222222222222222222222222222222222222222".to_string(),
            amount_wei: "500000000000000000".to_string(),
            chain_id: 84532,
            vault: "0x1111111111111111111111111111111111111111".to_string(),
            nonce: 42,
        };
        let signed = signer.sign_authorization(&auth).unwrap();

        export_intent_to_file(&signed, &filepath).unwrap();
        let loaded = load_intent_from_file(&filepath).unwrap();
        assert_eq!(signed, loaded);

        let public_values = verify_and_encode_intent(&loaded).unwrap();
        assert_eq!(public_values.len(), 192);
    }
}

pub mod crypto;
pub mod models;
pub mod storage;

use crypto::IntentSigner;
use models::TransferAuthorization;
use sp1_pqc_verifier::{
    verify_and_encode_intent, DILITHIUM_PUBLIC_KEY_BYTES, DILITHIUM_SIGNATURE_BYTES,
};
use std::env;
use std::path::PathBuf;
use std::process;

struct CliConfig {
    recipient: String,
    amount_wei: String,
    chain_id: u64,
    vault: String,
    nonce: u64,
    out_path: Option<PathBuf>,
}

fn parse_args() -> Result<CliConfig, String> {
    // Default offline demo parameters (labelled sample addresses and amount; no live keys or network calls).
    let mut cfg = CliConfig {
        recipient: "0x2222222222222222222222222222222222222222".to_string(),
        amount_wei: "250000000000000000".to_string(),
        chain_id: 84532,
        vault: "0x1111111111111111111111111111111111111111".to_string(),
        nonce: 1,
        out_path: None,
    };

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--recipient" => {
                cfg.recipient = args.next().ok_or("missing value for --recipient")?;
            }
            "--amount-wei" => {
                cfg.amount_wei = args.next().ok_or("missing value for --amount-wei")?;
            }
            "--chain-id" => {
                let v = args.next().ok_or("missing value for --chain-id")?;
                cfg.chain_id = v.parse::<u64>().map_err(|_| "invalid u64 for --chain-id")?;
            }
            "--vault" => {
                cfg.vault = args.next().ok_or("missing value for --vault")?;
            }
            "--nonce" => {
                let v = args.next().ok_or("missing value for --nonce")?;
                cfg.nonce = v.parse::<u64>().map_err(|_| "invalid u64 for --nonce")?;
            }
            "--out" => {
                let v = args.next().ok_or("missing value for --out")?;
                cfg.out_path = Some(PathBuf::from(v));
            }
            "--help" | "-h" => {
                println!(
                    "Usage: cargo run -p client -- [--recipient 0x...] [--amount-wei <wei>] [--chain-id <id>] [--vault 0x...] [--nonce <n>] [--out intent.json]"
                );
                process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    Ok(cfg)
}

fn main() {
    let cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Argument error: {e}");
            process::exit(2);
        }
    };

    let auth = TransferAuthorization {
        recipient: cfg.recipient,
        amount_wei: cfg.amount_wei,
        chain_id: cfg.chain_id,
        vault: cfg.vault,
        nonce: cfg.nonce,
    };

    let signer = IntentSigner::new();
    let signed = match signer.sign_authorization(&auth) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Authorization rejected: {e}");
            process::exit(1);
        }
    };

    let public_values = verify_and_encode_intent(&signed)
        .expect("freshly signed Dilithium3 authorization must pass guest verifier");

    println!("Algorithm:        NIST Round-3 CRYSTALS-Dilithium Mode 3 (pqc_dilithium 0.2)");
    println!(
        "Key / Sig Sizes:  public_key={} bytes, signature={} bytes",
        DILITHIUM_PUBLIC_KEY_BYTES, DILITHIUM_SIGNATURE_BYTES
    );
    println!("SignerPubKeyHash: {}", signer.public_key_hash_hex());
    println!("Recipient:        {}", signed.authorization.recipient);
    println!("Amount (wei):     {}", signed.authorization.amount_wei);
    println!("Chain ID:         {}", signed.authorization.chain_id);
    println!("Vault Address:    {}", signed.authorization.vault);
    println!("Nonce:            {}", signed.authorization.nonce);
    println!(
        "PublicValues ({} bytes ABI):\n0x{}",
        public_values.len(),
        hex::encode(&public_values)
    );

    if let Some(path) = cfg.out_path {
        if let Err(e) = storage::export_intent_to_file(&signed, &path) {
            eprintln!("Failed to write {}: {e}", path.display());
            process::exit(1);
        }
        println!("Saved signed intent JSON to {}", path.display());
    }
}

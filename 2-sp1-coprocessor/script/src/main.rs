use sp1_pqc_verifier::SignedTransferIntent;
use sp1_sdk::prelude::*;
use sp1_sdk::{HashableKey, Prover, ProverClient, SP1Stdin};
use std::env;
use std::fs;
use std::path::PathBuf;

pub const ELF: &[u8] = include_bytes!(env!("SP1_PROGRAM_ELF"));

/// Host runner for the SP1 RISC-V guest program (`../program`).
///
/// Requires the SP1 toolchain (`sp1up -v v6.0.2`).
/// Modes:
///   --execute        Runs the guest inside the SP1 RISC-V executor without generating a ZK proof.
///   --prove-groth16  Generates an EVM-verifiable BN254 Groth16 proof (requires >=16 GB RAM + Docker locally, or Succinct Prover Network).
///   --prove-plonk    Generates an EVM-verifiable BN254 PLONK proof (requires >=64 GB RAM + Docker locally, or Succinct Prover Network).
///
/// Note: BN254 Groth16 and PLONK wrappers enable ~270k-300k gas EVM verification via `ISP1Verifier.sol`,
/// but BN254 elliptic-curve pairings are vulnerable to Shor's algorithm (not post-quantum end-to-end).
#[tokio::main]
async fn main() {
    let mut mode = String::from("execute");
    let mut intent_path = PathBuf::from("../../intent.json");
    let mut out_path = PathBuf::from("proof.json");

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--execute" => mode = String::from("execute"),
            "--prove-groth16" => mode = String::from("groth16"),
            "--prove-plonk" => mode = String::from("plonk"),
            "--intent" => intent_path = PathBuf::from(args.next().expect("missing --intent path")),
            "--out" => out_path = PathBuf::from(args.next().expect("missing --out path")),
            other => panic!("unknown argument: {other}"),
        }
    }

    let raw = fs::read_to_string(&intent_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", intent_path.display()));
    let intent: SignedTransferIntent =
        serde_json::from_str(&raw).expect("failed to parse SignedTransferIntent JSON");

    let client = ProverClient::from_env().await;
    let mut stdin = SP1Stdin::new();
    stdin.write(&intent);

    let pk = client
        .setup(sp1_sdk::Elf::Static(ELF))
        .await
        .expect("failed to setup SP1 proving key");
    let program_vkey = pk.verifying_key().bytes32().to_string();

    if mode == "execute" {
        let (public_values, report) = client
            .execute(sp1_sdk::Elf::Static(ELF), stdin)
            .await
            .expect("SP1 RISC-V execution failed");
        println!("Program VKey:   {program_vkey}");
        println!(
            "Total Cycles:   {}",
            report.total_instruction_count()
        );
        println!(
            "Public Values:  0x{}",
            hex::encode(public_values.as_slice())
        );
        return;
    }

    let proof = match mode.as_str() {
        "groth16" => client
            .prove(&pk, stdin)
            .groth16()
            .await
            .expect("Groth16 proof generation failed"),
        "plonk" => client
            .prove(&pk, stdin)
            .plonk()
            .await
            .expect("PLONK proof generation failed"),
        _ => unreachable!(),
    };

    let evm_proof_bytes = proof.bytes();
    let public_values_bytes = proof.public_values.as_slice();

    let artifact = serde_json::json!({
        "mode": mode,
        "programVKey": program_vkey,
        "publicValues": format!("0x{}", hex::encode(public_values_bytes)),
        "proofBytes": format!("0x{}", hex::encode(evm_proof_bytes)),
    });

    fs::write(
        &out_path,
        serde_json::to_string_pretty(&artifact).expect("serialize proof artifact"),
    )
    .expect("failed to write proof artifact");
    println!("Wrote EVM-verifiable SP1 {mode} proof to {}", out_path.display());
}

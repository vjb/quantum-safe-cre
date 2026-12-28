// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title ISP1Verifier
/// @notice Official Succinct SP1 on-chain verifier interface (`SP1VerifierGateway`).
interface ISP1Verifier {
    /// @notice Verifies an SP1 SNARK proof against a program verification key and committed public values.
    /// @dev Must revert if the proof is invalid.
    function verifyProof(
        bytes32 programVKey,
        bytes calldata publicValues,
        bytes calldata proofBytes
    ) external view;
}

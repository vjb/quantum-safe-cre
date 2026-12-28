// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import {Test} from "forge-std/Test.sol";
import {ISP1Verifier} from "../src/ISP1Verifier.sol";
import {QuantumVault} from "../src/QuantumVault.sol";
import {MockSP1Verifier} from "./MockSP1Verifier.sol";

contract ReentrantRecipient {
    QuantumVault public immutable vault;
    bytes public attackPublicValues;
    bytes public attackProofBytes;

    constructor(QuantumVault _vault) {
        vault = _vault;
    }

    function stageReplay(
        bytes calldata publicValues,
        bytes calldata proofBytes
    ) external {
        attackPublicValues = publicValues;
        attackProofBytes = proofBytes;
    }

    receive() external payable {
        // Attempt reentrant replay with the exact same valid proof before outer call finishes
        vault.executeTransfer(attackPublicValues, attackProofBytes);
    }
}

contract QuantumVaultTest is Test {
    bytes32 internal constant PROGRAM_VKEY =
        0x00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff;
    bytes32 internal constant SIGNER_PUB_KEY_HASH =
        0x9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08;
    address internal constant RECIPIENT =
        0x2222222222222222222222222222222222222222;
    address internal constant ATTACKER =
        0x9999999999999999999999999999999999999999;
    bytes internal constant VALID_PROOF =
        hex"a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

    MockSP1Verifier internal mockVerifier;
    QuantumVault internal vault;

    function setUp() public {
        vm.chainId(84532);
        mockVerifier = new MockSP1Verifier();
        vault = new QuantumVault(
            mockVerifier,
            PROGRAM_VKEY,
            SIGNER_PUB_KEY_HASH
        );
        vm.deal(address(vault), 10 ether);
    }

    function _encodeValues(
        bytes32 pubKeyHash,
        address recipient,
        uint256 amount,
        uint256 chainId,
        address targetVault,
        uint256 nonce
    ) internal pure returns (bytes memory) {
        return
            abi.encode(
                pubKeyHash,
                recipient,
                amount,
                chainId,
                targetVault,
                nonce
            );
    }

    function testConstructorRejectsZeroParameters() public {
        vm.expectRevert(QuantumVault.ZeroVerifierAddress.selector);
        new QuantumVault(
            ISP1Verifier(address(0)),
            PROGRAM_VKEY,
            SIGNER_PUB_KEY_HASH
        );

        vm.expectRevert(QuantumVault.ZeroProgramVKey.selector);
        new QuantumVault(mockVerifier, bytes32(0), SIGNER_PUB_KEY_HASH);

        vm.expectRevert(QuantumVault.ZeroSignerPubKeyHash.selector);
        new QuantumVault(mockVerifier, PROGRAM_VKEY, bytes32(0));
    }

    function testValidRegisteredProofExecutesTransfer() public {
        uint256 amount = 0.25 ether;
        uint256 nonce = 1;
        bytes memory publicValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            amount,
            block.chainid,
            address(vault),
            nonce
        );

        mockVerifier.registerValidProof(PROGRAM_VKEY, publicValues, VALID_PROOF);

        uint256 vaultBefore = address(vault).balance;
        uint256 recipientBefore = RECIPIENT.balance;

        vm.expectEmit(true, true, true, true, address(vault));
        emit QuantumVault.TransferExecuted(
            nonce,
            RECIPIENT,
            amount,
            SIGNER_PUB_KEY_HASH
        );

        vault.executeTransfer(publicValues, VALID_PROOF);

        assertTrue(vault.usedNonces(nonce));
        assertEq(address(vault).balance, vaultBefore - amount);
        assertEq(RECIPIENT.balance, recipientBefore + amount);
    }

    function testForgedOrEmptyProofBytesReverts() public {
        bytes memory publicValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            block.chainid,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(PROGRAM_VKEY, publicValues, VALID_PROOF);

        // Forged non-empty proof bytes must revert
        vm.expectRevert(MockSP1Verifier.MockProofRejected.selector);
        vault.executeTransfer(publicValues, hex"deadbeef");

        // Empty proof bytes must revert
        vm.expectRevert(MockSP1Verifier.MockProofRejected.selector);
        vault.executeTransfer(publicValues, "");

        assertFalse(vault.usedNonces(1));
        assertEq(RECIPIENT.balance, 0);
    }

    function testWrongProgramVKeyReverts() public {
        bytes memory publicValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            block.chainid,
            address(vault),
            1
        );
        bytes32 wrongVKey = bytes32(uint256(0xdead));
        mockVerifier.registerValidProof(wrongVKey, publicValues, VALID_PROOF);

        vm.expectRevert(MockSP1Verifier.MockProofRejected.selector);
        vault.executeTransfer(publicValues, VALID_PROOF);
    }

    function testAlteredAmountOrZeroAmountReverts() public {
        bytes memory honestValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            block.chainid,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(PROGRAM_VKEY, honestValues, VALID_PROOF);

        // Attacker inflates amount in publicValues while reusing the original proof
        bytes memory inflatedValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            5 ether,
            block.chainid,
            address(vault),
            1
        );
        vm.expectRevert(MockSP1Verifier.MockProofRejected.selector);
        vault.executeTransfer(inflatedValues, VALID_PROOF);

        // Zero amount is rejected before reaching the verifier
        bytes memory zeroAmountValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0,
            block.chainid,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            zeroAmountValues,
            VALID_PROOF
        );
        vm.expectRevert(QuantumVault.ZeroAmount.selector);
        vault.executeTransfer(zeroAmountValues, VALID_PROOF);

        // Amount exceeding vault balance reverts cleanly
        bytes memory excessiveValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            100 ether,
            block.chainid,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            excessiveValues,
            VALID_PROOF
        );
        vm.expectRevert(
            abi.encodeWithSelector(
                QuantumVault.InsufficientVaultBalance.selector,
                10 ether,
                100 ether
            )
        );
        vault.executeTransfer(excessiveValues, VALID_PROOF);
    }

    function testAlteredRecipientOrZeroRecipientReverts() public {
        bytes memory honestValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            block.chainid,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(PROGRAM_VKEY, honestValues, VALID_PROOF);

        // Attacker substitutes their own address as recipient
        bytes memory hijackedValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            ATTACKER,
            0.25 ether,
            block.chainid,
            address(vault),
            1
        );
        vm.expectRevert(MockSP1Verifier.MockProofRejected.selector);
        vault.executeTransfer(hijackedValues, VALID_PROOF);
        assertEq(ATTACKER.balance, 0);

        // Zero recipient is rejected even if registered
        bytes memory zeroRecipientValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            address(0),
            0.25 ether,
            block.chainid,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            zeroRecipientValues,
            VALID_PROOF
        );
        vm.expectRevert(QuantumVault.ZeroRecipient.selector);
        vault.executeTransfer(zeroRecipientValues, VALID_PROOF);
    }

    function testWrongSignerPubKeyHashReverts() public {
        bytes32 attackerPubKeyHash = bytes32(uint256(0xbadc0de));
        bytes memory attackerValues = _encodeValues(
            attackerPubKeyHash,
            ATTACKER,
            1 ether,
            block.chainid,
            address(vault),
            1
        );
        // Even if an attacker generates a genuine SP1 proof for their own Dilithium keypair:
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            attackerValues,
            VALID_PROOF
        );

        vm.expectRevert(
            abi.encodeWithSelector(
                QuantumVault.InvalidSignerPubKeyHash.selector,
                attackerPubKeyHash,
                SIGNER_PUB_KEY_HASH
            )
        );
        vault.executeTransfer(attackerValues, VALID_PROOF);
    }

    function testWrongChainIdReverts() public {
        uint256 otherChainId = 421614;
        bytes memory crossChainReplayValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            otherChainId,
            address(vault),
            1
        );
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            crossChainReplayValues,
            VALID_PROOF
        );

        vm.expectRevert(
            abi.encodeWithSelector(
                QuantumVault.InvalidChainId.selector,
                otherChainId,
                block.chainid
            )
        );
        vault.executeTransfer(crossChainReplayValues, VALID_PROOF);
    }

    function testWrongVaultAddressReverts() public {
        address otherVault = 0x5555555555555555555555555555555555555555;
        bytes memory wrongVaultValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            block.chainid,
            otherVault,
            1
        );
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            wrongVaultValues,
            VALID_PROOF
        );

        vm.expectRevert(
            abi.encodeWithSelector(
                QuantumVault.InvalidVaultAddress.selector,
                otherVault,
                address(vault)
            )
        );
        vault.executeTransfer(wrongVaultValues, VALID_PROOF);
    }

    function testReplayedNonceReverts() public {
        bytes memory publicValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            0.25 ether,
            block.chainid,
            address(vault),
            42
        );
        mockVerifier.registerValidProof(PROGRAM_VKEY, publicValues, VALID_PROOF);

        vault.executeTransfer(publicValues, VALID_PROOF);
        assertEq(RECIPIENT.balance, 0.25 ether);

        vm.expectRevert(
            abi.encodeWithSelector(QuantumVault.NonceAlreadyUsed.selector, 42)
        );
        vault.executeTransfer(publicValues, VALID_PROOF);
        assertEq(RECIPIENT.balance, 0.25 ether);
    }

    function testMalformedPublicValuesLengthReverts() public {
        vm.expectRevert(
            abi.encodeWithSelector(
                QuantumVault.InvalidPublicValuesLength.selector,
                0
            )
        );
        vault.executeTransfer("", VALID_PROOF);

        bytes memory tooLong = new bytes(224);
        vm.expectRevert(
            abi.encodeWithSelector(
                QuantumVault.InvalidPublicValuesLength.selector,
                224
            )
        );
        vault.executeTransfer(tooLong, VALID_PROOF);
    }

    function testReentrancyDuringTransferReverts() public {
        ReentrantRecipient malicious = new ReentrantRecipient(vault);
        bytes memory publicValues = _encodeValues(
            SIGNER_PUB_KEY_HASH,
            address(malicious),
            1 ether,
            block.chainid,
            address(vault),
            99
        );
        mockVerifier.registerValidProof(PROGRAM_VKEY, publicValues, VALID_PROOF);
        malicious.stageReplay(publicValues, VALID_PROOF);

        vm.expectRevert(QuantumVault.EthTransferFailed.selector);
        vault.executeTransfer(publicValues, VALID_PROOF);

        assertFalse(vault.usedNonces(99));
        assertEq(address(vault).balance, 10 ether);
    }

    function testCrossLanguageRustPublicValuesMatchSolidityAbi() public {
        // Exact 192-byte ABI vector verified in `2-sp1-coprocessor/verifier/src/lib.rs`:
        // `test_cross_language_abi_vector_matches_solidity`.
        bytes memory rustGuestOutput = hex"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
            hex"0000000000000000000000002222222222222222222222222222222222222222"
            hex"00000000000000000000000000000000000000000000000003782dace9d90000"
            hex"0000000000000000000000000000000000000000000000000000000000014a34"
            hex"0000000000000000000000001111111111111111111111111111111111111111"
            hex"0000000000000000000000000000000000000000000000000000000000000007";

        address expectedVault = 0x1111111111111111111111111111111111111111;
        bytes memory solidityEncoded = abi.encode(
            SIGNER_PUB_KEY_HASH,
            RECIPIENT,
            uint256(250_000_000_000_000_000),
            uint256(84532),
            expectedVault,
            uint256(7)
        );

        // 1. Byte-for-byte ABI equivalence between Rust `CommittedPublicValues::abi_encode` and Solidity `abi.encode`
        assertEq(rustGuestOutput.length, 192);
        assertEq(rustGuestOutput, solidityEncoded);

        // 2. End-to-end execution of Rust guest output on QuantumVault deployed at `expectedVault`
        vm.etch(expectedVault, address(vault).code);
        vm.deal(expectedVault, 1 ether);
        mockVerifier.registerValidProof(
            PROGRAM_VKEY,
            rustGuestOutput,
            VALID_PROOF
        );

        QuantumVault(payable(expectedVault)).executeTransfer(
            rustGuestOutput,
            VALID_PROOF
        );

        assertTrue(QuantumVault(payable(expectedVault)).usedNonces(7));
        assertEq(RECIPIENT.balance, 0.25 ether);
        assertEq(expectedVault.balance, 0.75 ether);
    }
}

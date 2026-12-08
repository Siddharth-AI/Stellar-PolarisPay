#![cfg(test)]
#![allow(clippy::inconsistent_digit_grouping)]
#![allow(clippy::bool_assert_comparison)]

use crate::{
    errors::PolarisError,
    types::{EscrowStatus, MilestoneInput, MilestoneStatus},
    PolarisEscrowContract, PolarisEscrowContractClient,
};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token, Address, Env, String, Vec,
};

pub struct TestEnv<'a> {
    pub env: Env,
    pub contract_id: Address,
    pub client: PolarisEscrowContractClient<'a>,
    pub token_address: Address,
    pub token_client: token::Client<'a>,
    pub admin: Address,
    pub employer: Address,
    pub contractor: Address,
    pub arbiter: Address,
}

impl<'a> TestEnv<'a> {
    pub fn setup() -> Self {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let employer = Address::generate(&env);
        let contractor = Address::generate(&env);
        let arbiter = Address::generate(&env);

        let contract_id = env.register_contract(None, PolarisEscrowContract);
        let client = PolarisEscrowContractClient::new(&env, &contract_id);

        let token_admin = Address::generate(&env);
        let token_address = env
            .register_stellar_asset_contract_v2(token_admin.clone())
            .address();
        let token_client = token::Client::new(&env, &token_address);
        let token_admin_client = token::StellarAssetClient::new(&env, &token_address);

        // Mint 100,000 USDC (in 7 decimals: 100,000_0000000)
        token_admin_client.mint(&employer, &100_000_0000000);

        client.initialize(&admin);

        TestEnv {
            env,
            contract_id,
            client,
            token_address,
            token_client,
            admin,
            employer,
            contractor,
            arbiter,
        }
    }

    fn milestone(&self, description: &str, amount: i128, deadline: u64) -> MilestoneInput {
        MilestoneInput {
            description: String::from_str(&self.env, description),
            amount,
            deadline,
        }
    }

    fn create_single(&self, amount: i128, deadline: u64) -> u64 {
        let mut milestones = Vec::new(&self.env);
        milestones.push_back(self.milestone("Single deliverable", amount, deadline));
        self.client.create_escrow(
            &self.employer,
            &self.contractor,
            &self.arbiter,
            &self.token_address,
            &String::from_str(&self.env, "Test agreement"),
            &milestones,
        )
    }
}

#[test]
fn test_initialize_and_admin() {
    let t = TestEnv::setup();
    assert_eq!(t.client.get_admin(), t.admin);
    assert_eq!(t.client.is_paused(), false);
    assert_eq!(t.client.get_escrow_count(), 0);

    t.client.set_paused(&true);
    assert_eq!(t.client.is_paused(), true);
    t.client.set_paused(&false);
    assert_eq!(t.client.is_paused(), false);
}

#[test]
fn test_create_and_complete_escrow_lifecycle() {
    let t = TestEnv::setup();

    let mut milestones = Vec::new(&t.env);
    milestones.push_back(MilestoneInput {
        description: String::from_str(&t.env, "Phase 1: Architecture & Smart Contracts"),
        amount: 3_000_0000000,
        deadline: 1000,
    });
    milestones.push_back(MilestoneInput {
        description: String::from_str(&t.env, "Phase 2: Frontend & Indexer Integration"),
        amount: 2_000_0000000,
        deadline: 2000,
    });

    let title = String::from_str(&t.env, "Stellar PolarisPay Core Build");

    let escrow_id = t.client.create_escrow(
        &t.employer,
        &t.contractor,
        &t.arbiter,
        &t.token_address,
        &title,
        &milestones,
    );

    assert_eq!(escrow_id, 1);
    assert_eq!(t.client.get_escrow_count(), 1);

    // Verify employer balance deducted and contract funded
    assert_eq!(t.token_client.balance(&t.contract_id), 5_000_0000000);
    assert_eq!(t.token_client.balance(&t.employer), 95_000_0000000);

    let escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(escrow.total_amount, 5_000_0000000);
    assert_eq!(escrow.remaining_balance, 5_000_0000000);
    assert_eq!(escrow.released_amount, 0);
    assert_eq!(escrow.status, EscrowStatus::Active);

    // Contractor submits milestone 0
    let proof_hash = String::from_str(&t.env, "ipfs://bafybeicontracts-v1");
    t.client
        .submit_milestone(&t.contractor, &escrow_id, &0, &proof_hash);

    let escrow_after_sub = t.client.get_escrow(&escrow_id);
    assert_eq!(
        escrow_after_sub.milestones.get(0).unwrap().status,
        MilestoneStatus::Submitted
    );

    // Employer approves milestone 0
    t.client.approve_milestone(&t.employer, &escrow_id, &0);

    // Verify contractor received payment
    assert_eq!(t.token_client.balance(&t.contractor), 3_000_0000000);
    assert_eq!(t.token_client.balance(&t.contract_id), 2_000_0000000);

    let escrow_after_m0 = t.client.get_escrow(&escrow_id);
    assert_eq!(escrow_after_m0.remaining_balance, 2_000_0000000);
    assert_eq!(escrow_after_m0.released_amount, 3_000_0000000);
    assert_eq!(escrow_after_m0.status, EscrowStatus::Active);

    // Contractor submits and employer approves milestone 1
    let proof_2 = String::from_str(&t.env, "ipfs://bafybeifrontend-v1");
    t.client
        .submit_milestone(&t.contractor, &escrow_id, &1, &proof_2);
    t.client.approve_milestone(&t.employer, &escrow_id, &1);

    // Verify final state
    assert_eq!(t.token_client.balance(&t.contractor), 5_000_0000000);
    assert_eq!(t.token_client.balance(&t.contract_id), 0);

    let final_escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(final_escrow.remaining_balance, 0);
    assert_eq!(final_escrow.released_amount, 5_000_0000000);
    assert_eq!(final_escrow.status, EscrowStatus::Completed);
}

#[test]
fn test_dispute_resolution_workflow() {
    let t = TestEnv::setup();

    let mut milestones = Vec::new(&t.env);
    milestones.push_back(MilestoneInput {
        description: String::from_str(&t.env, "Full Project Milestone"),
        amount: 4_000_0000000,
        deadline: 5000,
    });

    let title = String::from_str(&t.env, "Dispute Resolution Test");
    let escrow_id = t.client.create_escrow(
        &t.employer,
        &t.contractor,
        &t.arbiter,
        &t.token_address,
        &title,
        &milestones,
    );

    // Employer raises dispute
    let reason = String::from_str(&t.env, "Milestone specifications were not met");
    t.client.raise_dispute(&t.employer, &escrow_id, &reason);

    let escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(escrow.status, EscrowStatus::Disputed);

    // Arbiter inspects and resolves dispute: 50/50 split (2,000 to client, 2,000 to contractor)
    t.client
        .resolve_dispute(&t.arbiter, &escrow_id, &2_000_0000000, &2_000_0000000);

    assert_eq!(t.token_client.balance(&t.contractor), 2_000_0000000);
    assert_eq!(t.token_client.balance(&t.employer), 98_000_0000000); // 96k remaining + 2k returned
    assert_eq!(t.token_client.balance(&t.contract_id), 0);

    let final_escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(final_escrow.status, EscrowStatus::Completed);
    assert_eq!(final_escrow.remaining_balance, 0);
    assert_eq!(final_escrow.released_amount, 2_000_0000000);
    assert_eq!(final_escrow.refunded_amount, 2_000_0000000);
    assert_eq!(
        final_escrow.released_amount + final_escrow.refunded_amount,
        final_escrow.total_amount
    );
}

#[test]
fn test_timeout_refund_after_deadline() {
    let t = TestEnv::setup();

    let mut milestones = Vec::new(&t.env);
    milestones.push_back(MilestoneInput {
        description: String::from_str(&t.env, "Urgent Audit Milestone"),
        amount: 1_500_0000000,
        deadline: 500, // Deadline at timestamp 500
    });

    let title = String::from_str(&t.env, "Timeout Test");
    let escrow_id = t.client.create_escrow(
        &t.employer,
        &t.contractor,
        &t.arbiter,
        &t.token_address,
        &title,
        &milestones,
    );

    // Warp ledger time past deadline
    t.env.ledger().set_timestamp(600);

    // Employer claims timeout refund
    t.client.claim_timeout_refund(&t.employer, &escrow_id);

    // Employer should have entire 100,000 USDC back
    assert_eq!(t.token_client.balance(&t.employer), 100_000_0000000);
    assert_eq!(t.token_client.balance(&t.contract_id), 0);

    let escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(escrow.status, EscrowStatus::Refunded);
    assert_eq!(escrow.remaining_balance, 0);
    assert_eq!(escrow.refunded_amount, 1_500_0000000);
}

#[test]
fn test_invariant_balance_preservation() {
    let t = TestEnv::setup();

    let mut milestones = Vec::new(&t.env);
    milestones.push_back(MilestoneInput {
        description: String::from_str(&t.env, "Milestone A"),
        amount: 1_234_5678900,
        deadline: 1000,
    });
    milestones.push_back(MilestoneInput {
        description: String::from_str(&t.env, "Milestone B"),
        amount: 8_765_4321100,
        deadline: 2000,
    });

    let title = String::from_str(&t.env, "Invariant Test");
    let escrow_id = t.client.create_escrow(
        &t.employer,
        &t.contractor,
        &t.arbiter,
        &t.token_address,
        &title,
        &milestones,
    );

    let initial_escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(
        initial_escrow.remaining_balance
            + initial_escrow.released_amount
            + initial_escrow.refunded_amount,
        initial_escrow.total_amount
    );
    assert_eq!(
        t.token_client.balance(&t.contract_id),
        initial_escrow.total_amount
    );

    // Partial approval
    let proof = String::from_str(&t.env, "ipfs://proof-a");
    t.client
        .submit_milestone(&t.contractor, &escrow_id, &0, &proof);
    t.client.approve_milestone(&t.employer, &escrow_id, &0);

    let mid_escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(
        mid_escrow.remaining_balance + mid_escrow.released_amount + mid_escrow.refunded_amount,
        mid_escrow.total_amount
    );
    assert_eq!(
        t.token_client.balance(&t.contract_id),
        mid_escrow.remaining_balance
    );
}

#[test]
fn test_initialize_is_single_use_and_required() {
    let env = Env::default();
    env.mock_all_auths();
    let contract_id = env.register_contract(None, PolarisEscrowContract);
    let client = PolarisEscrowContractClient::new(&env, &contract_id);

    assert_eq!(
        client.try_get_admin(),
        Err(Ok(PolarisError::NotInitialized))
    );

    let admin = Address::generate(&env);
    client.initialize(&admin);
    assert_eq!(
        client.try_initialize(&admin),
        Err(Ok(PolarisError::AlreadyInitialized))
    );
}

#[test]
fn test_create_escrow_rejects_invalid_parties_and_inputs() {
    let t = TestEnv::setup();
    let title = String::from_str(&t.env, "Validation");
    let mut milestones = Vec::new(&t.env);
    milestones.push_back(t.milestone("Deliverable", 100, 1000));

    // Client and contractor must be distinct.
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.employer,
            &t.arbiter,
            &t.token_address,
            &title,
            &milestones,
        ),
        Err(Ok(PolarisError::InvalidParties))
    );

    // Arbiter must be independent of both parties.
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.contractor,
            &t.token_address,
            &title,
            &milestones,
        ),
        Err(Ok(PolarisError::InvalidParties))
    );

    // Empty titles are rejected.
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &String::from_str(&t.env, ""),
            &milestones,
        ),
        Err(Ok(PolarisError::InvalidTitle))
    );

    // Zero milestones are rejected.
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &title,
            &Vec::new(&t.env),
        ),
        Err(Ok(PolarisError::ZeroMilestones))
    );
}

#[test]
fn test_create_escrow_rejects_invalid_milestones() {
    let t = TestEnv::setup();
    let title = String::from_str(&t.env, "Validation");

    let mut zero_amount = Vec::new(&t.env);
    zero_amount.push_back(t.milestone("Free work", 0, 1000));
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &title,
            &zero_amount,
        ),
        Err(Ok(PolarisError::InvalidAmount))
    );

    let mut past_deadline = Vec::new(&t.env);
    past_deadline.push_back(t.milestone("Late", 100, 0));
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &title,
            &past_deadline,
        ),
        Err(Ok(PolarisError::InvalidDeadline))
    );

    let mut empty_description = Vec::new(&t.env);
    empty_description.push_back(t.milestone("", 100, 1000));
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &title,
            &empty_description,
        ),
        Err(Ok(PolarisError::EmptyDescription))
    );

    let mut too_many = Vec::new(&t.env);
    for i in 0..21u32 {
        let description = String::from_str(&t.env, "Milestone");
        too_many.push_back(MilestoneInput {
            description,
            amount: 10,
            deadline: 1000 + i as u64,
        });
    }
    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &title,
            &too_many,
        ),
        Err(Ok(PolarisError::TooManyMilestones))
    );
}

#[test]
fn test_only_contractor_may_submit_and_only_client_may_approve() {
    let t = TestEnv::setup();
    let escrow_id = t.create_single(1000, 1000);
    let proof = String::from_str(&t.env, "ipfs://proof");

    assert_eq!(
        t.client
            .try_submit_milestone(&t.employer, &escrow_id, &0, &proof),
        Err(Ok(PolarisError::Unauthorized)),
        "client must not submit deliverables"
    );
    assert_eq!(
        t.client
            .try_submit_milestone(&t.arbiter, &escrow_id, &0, &proof),
        Err(Ok(PolarisError::Unauthorized)),
        "arbiter must not submit deliverables"
    );

    t.client
        .submit_milestone(&t.contractor, &escrow_id, &0, &proof);
    assert_eq!(
        t.client
            .try_approve_milestone(&t.contractor, &escrow_id, &0),
        Err(Ok(PolarisError::Unauthorized)),
        "contractor must not approve their own work"
    );
}

#[test]
fn test_milestone_state_transitions_are_enforced() {
    let t = TestEnv::setup();
    // Two milestones keep the escrow Active after the first approval, so
    // double-approval and resubmission paths can be exercised.
    let mut milestones = Vec::new(&t.env);
    milestones.push_back(t.milestone("First", 500, 1000));
    milestones.push_back(t.milestone("Second", 500, 1000));
    let escrow_id = t.client.create_escrow(
        &t.employer,
        &t.contractor,
        &t.arbiter,
        &t.token_address,
        &String::from_str(&t.env, "Two milestone agreement"),
        &milestones,
    );
    let proof = String::from_str(&t.env, "ipfs://proof");

    // Pending milestones cannot be approved.
    assert_eq!(
        t.client.try_approve_milestone(&t.employer, &escrow_id, &0),
        Err(Ok(PolarisError::MilestoneNotSubmitted))
    );

    // Empty proofs are rejected.
    assert_eq!(
        t.client
            .try_submit_milestone(&t.contractor, &escrow_id, &0, &String::from_str(&t.env, ""),),
        Err(Ok(PolarisError::EmptyProofHash))
    );

    // Unknown milestones are rejected.
    assert_eq!(
        t.client
            .try_submit_milestone(&t.contractor, &escrow_id, &7, &proof),
        Err(Ok(PolarisError::MilestoneNotFound))
    );

    t.client
        .submit_milestone(&t.contractor, &escrow_id, &0, &proof);
    t.client.approve_milestone(&t.employer, &escrow_id, &0);

    // Approved milestones cannot be approved twice or resubmitted.
    assert_eq!(
        t.client.try_approve_milestone(&t.employer, &escrow_id, &0),
        Err(Ok(PolarisError::MilestoneNotSubmitted))
    );
    assert_eq!(
        t.client
            .try_submit_milestone(&t.contractor, &escrow_id, &0, &proof),
        Err(Ok(PolarisError::MilestoneAlreadyApproved))
    );
}

#[test]
fn test_submission_after_deadline_is_rejected() {
    let t = TestEnv::setup();
    let escrow_id = t.create_single(1000, 500);
    t.env.ledger().set_timestamp(501);

    assert_eq!(
        t.client.try_submit_milestone(
            &t.contractor,
            &escrow_id,
            &0,
            &String::from_str(&t.env, "ipfs://late"),
        ),
        Err(Ok(PolarisError::DeadlinePassed))
    );
}

#[test]
fn test_dispute_rules_and_payout_validation() {
    let t = TestEnv::setup();
    let escrow_id = t.create_single(4_000_0000000, 5000);
    let reason = String::from_str(&t.env, "Deliverable does not match the specification");
    let outsider = Address::generate(&t.env);

    // Only the client or contractor may open a dispute.
    assert_eq!(
        t.client.try_raise_dispute(&outsider, &escrow_id, &reason),
        Err(Ok(PolarisError::Unauthorized))
    );

    t.client.raise_dispute(&t.employer, &escrow_id, &reason);

    // A disputed escrow cannot be disputed again or mutated by the contractor.
    assert_eq!(
        t.client
            .try_raise_dispute(&t.contractor, &escrow_id, &reason),
        Err(Ok(PolarisError::EscrowInDispute))
    );
    assert_eq!(
        t.client.try_submit_milestone(
            &t.contractor,
            &escrow_id,
            &0,
            &String::from_str(&t.env, "ipfs://proof"),
        ),
        Err(Ok(PolarisError::EscrowInDispute))
    );

    // Only the designated arbiter may resolve.
    assert_eq!(
        t.client
            .try_resolve_dispute(&outsider, &escrow_id, &2_000_0000000, &2_000_0000000),
        Err(Ok(PolarisError::Unauthorized))
    );

    // Payouts must cover the entire remaining balance.
    assert_eq!(
        t.client
            .try_resolve_dispute(&t.arbiter, &escrow_id, &1000, &1000),
        Err(Ok(PolarisError::InvalidDisputeDistribution))
    );

    // Negative payouts are rejected even when they sum to the balance.
    assert_eq!(
        t.client
            .try_resolve_dispute(&t.arbiter, &escrow_id, &-1, &4_000_0000001),
        Err(Ok(PolarisError::InvalidDisputeDistribution))
    );

    t.client
        .resolve_dispute(&t.arbiter, &escrow_id, &2_000_0000000, &2_000_0000000);

    let escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(escrow.status, EscrowStatus::Completed);
    assert_eq!(
        escrow.released_amount + escrow.refunded_amount + escrow.remaining_balance,
        escrow.total_amount
    );
}

#[test]
fn test_pause_blocks_state_changing_operations() {
    let t = TestEnv::setup();
    let escrow_id = t.create_single(1000, 5000);
    let proof = String::from_str(&t.env, "ipfs://proof");
    let reason = String::from_str(&t.env, "Paused protocol");
    t.client.set_paused(&true);
    assert_eq!(t.client.is_paused(), true);

    let mut milestones = Vec::new(&t.env);
    milestones.push_back(t.milestone("Blocked", 100, 5000));
    let title = String::from_str(&t.env, "Blocked escrow");

    assert_eq!(
        t.client.try_create_escrow(
            &t.employer,
            &t.contractor,
            &t.arbiter,
            &t.token_address,
            &title,
            &milestones,
        ),
        Err(Ok(PolarisError::ContractPaused))
    );
    assert_eq!(
        t.client
            .try_submit_milestone(&t.contractor, &escrow_id, &0, &proof),
        Err(Ok(PolarisError::ContractPaused))
    );
    assert_eq!(
        t.client.try_approve_milestone(&t.employer, &escrow_id, &0),
        Err(Ok(PolarisError::ContractPaused))
    );
    assert_eq!(
        t.client.try_raise_dispute(&t.employer, &escrow_id, &reason),
        Err(Ok(PolarisError::ContractPaused))
    );
    assert_eq!(
        t.client.try_claim_timeout_refund(&t.employer, &escrow_id),
        Err(Ok(PolarisError::ContractPaused))
    );

    // Unpausing restores normal operation.
    t.client.set_paused(&false);
    t.client
        .submit_milestone(&t.contractor, &escrow_id, &0, &proof);
    t.client.approve_milestone(&t.employer, &escrow_id, &0);
    assert_eq!(t.client.get_escrow(&escrow_id).released_amount, 1000);
}

#[test]
fn test_admin_rotation_changes_authority() {
    let t = TestEnv::setup();
    let new_admin = Address::generate(&t.env);

    t.client.transfer_admin(&new_admin);
    assert_eq!(t.client.get_admin(), new_admin);

    // Rotating to the current admin is a no-op and rejected.
    assert_eq!(
        t.client.try_transfer_admin(&new_admin),
        Err(Ok(PolarisError::Unauthorized))
    );
}

#[test]
fn test_version_is_reported() {
    let t = TestEnv::setup();
    assert_eq!(
        t.client.version(),
        String::from_str(&t.env, env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn test_escrow_ids_increment_and_are_independent() {
    let t = TestEnv::setup();
    let first = t.create_single(1000, 5000);
    let second = t.create_single(2000, 5000);

    assert_eq!(first, 1);
    assert_eq!(second, 2);
    assert_eq!(t.client.get_escrow_count(), 2);
    assert_eq!(t.client.get_escrow(&first).total_amount, 1000);
    assert_eq!(t.client.get_escrow(&second).total_amount, 2000);
}

#[test]
fn test_refund_before_deadline_is_rejected() {
    let t = TestEnv::setup();
    let escrow_id = t.create_single(1000, 5000);

    assert_eq!(
        t.client.try_claim_timeout_refund(&t.employer, &escrow_id),
        Err(Ok(PolarisError::DeadlineNotPassed))
    );
}

#[test]
fn test_partial_refund_preserves_balance_invariant() {
    let t = TestEnv::setup();
    let mut milestones = Vec::new(&t.env);
    milestones.push_back(t.milestone("Approved", 1000, 1000));
    milestones.push_back(t.milestone("Expired", 500, 500));
    milestones.push_back(t.milestone("Future", 500, 5000));

    let escrow_id = t.client.create_escrow(
        &t.employer,
        &t.contractor,
        &t.arbiter,
        &t.token_address,
        &String::from_str(&t.env, "Partial refund"),
        &milestones,
    );

    t.client.submit_milestone(
        &t.contractor,
        &escrow_id,
        &0,
        &String::from_str(&t.env, "ipfs://approved"),
    );
    t.client.approve_milestone(&t.employer, &escrow_id, &0);

    t.env.ledger().set_timestamp(600);
    t.client.claim_timeout_refund(&t.employer, &escrow_id);

    let after_refund = t.client.get_escrow(&escrow_id);
    assert_eq!(after_refund.status, EscrowStatus::Active);
    assert_eq!(after_refund.released_amount, 1000);
    assert_eq!(after_refund.refunded_amount, 500);
    assert_eq!(after_refund.remaining_balance, 500);
    assert_eq!(
        after_refund.released_amount
            + after_refund.refunded_amount
            + after_refund.remaining_balance,
        after_refund.total_amount
    );

    // A refunded milestone can never re-enter the delivery flow.
    assert_eq!(
        t.client.try_submit_milestone(
            &t.contractor,
            &escrow_id,
            &1,
            &String::from_str(&t.env, "ipfs://revived"),
        ),
        Err(Ok(PolarisError::MilestoneAlreadyRefunded))
    );

    // Remaining work can still be completed.
    t.client.submit_milestone(
        &t.contractor,
        &escrow_id,
        &2,
        &String::from_str(&t.env, "ipfs://future"),
    );
    t.client.approve_milestone(&t.employer, &escrow_id, &2);

    let final_escrow = t.client.get_escrow(&escrow_id);
    assert_eq!(final_escrow.status, EscrowStatus::Completed);
    assert_eq!(final_escrow.remaining_balance, 0);
    assert_eq!(
        final_escrow.released_amount + final_escrow.refunded_amount,
        final_escrow.total_amount
    );
}

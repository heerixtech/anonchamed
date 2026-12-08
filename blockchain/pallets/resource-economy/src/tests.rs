use super::*;
use frame_support::{
	assert_noop, assert_ok, derive_impl, parameter_types,
	traits::{fungible::hold::Inspect, ConstU128, ConstU32},
	weights::Weight,
};
use sp_core::{ed25519, sr25519, Pair, H256};
use sp_runtime::{
	traits::IdentityLookup, AccountId32, BuildStorage, DispatchError, MultiSignature,
};

type Block = frame_system::mocking::MockBlockU32<Test>;

#[frame_support::runtime]
mod runtime {
	#[runtime::runtime]
	#[runtime::derive(
		RuntimeCall,
		RuntimeEvent,
		RuntimeError,
		RuntimeOrigin,
		RuntimeHoldReason,
		RuntimeFreezeReason,
		RuntimeSlashReason,
		RuntimeLockId,
		RuntimeTask,
		RuntimeViewFunction
	)]
	pub struct Test;

	#[runtime::pallet_index(0)]
	pub type System = frame_system::Pallet<Test>;
	#[runtime::pallet_index(1)]
	pub type Balances = pallet_balances::Pallet<Test>;
	#[runtime::pallet_index(2)]
	pub type Economy = crate::Pallet<Test>;
}

#[derive_impl(frame_system::config_preludes::TestDefaultConfig)]
impl frame_system::Config for Test {
	type Block = Block;
	type AccountId = AccountId32;
	type Lookup = IdentityLookup<Self::AccountId>;
	type AccountData = pallet_balances::AccountData<u128>;
}

#[derive_impl(pallet_balances::config_preludes::TestDefaultConfig)]
impl pallet_balances::Config for Test {
	type Balance = u128;
	type ExistentialDeposit = ConstU128<1>;
	type AccountStore = System;
}

parameter_types! {
	pub const TestWeight: Weight = Weight::from_parts(250_000_000, 16_384);
}

impl Config for Test {
	type RuntimeHoldReason = RuntimeHoldReason;
	type Currency = Balances;
	type VerifierOrigin = frame_system::EnsureRoot<AccountId32>;
	type VoucherSignature = MultiSignature;
	type StakeThreshold = ConstU128<50>;
	type UnstakedContracts = ConstU32<1>;
	type StakedContracts = ConstU32<4>;
	type UnstakedObjectBytes = ConstU32<64>;
	type StakedObjectBytes = ConstU32<1000>;
	type MaxOpenPerAccount = ConstU32<4>;
	type MaxLifetime = ConstU32<20>;
	type GracePeriod = ConstU32<3>;
	type DevelopmentWeight = TestWeight;
}

fn payer_key() -> sr25519::Pair {
	sr25519::Pair::from_seed(&[1; 32])
}

fn client() -> AccountId32 {
	AccountId32::new(payer_key().public().0)
}

fn provider() -> AccountId32 {
	AccountId32::new([2; 32])
}

fn outsider() -> AccountId32 {
	AccountId32::new([3; 32])
}

fn node_key() -> ed25519::Pair {
	ed25519::Pair::from_seed(&[4; 32])
}

const DIGEST: [u8; 32] = [5; 32];

fn externalities() -> sp_io::TestExternalities {
	let mut storage = frame_system::GenesisConfig::<Test>::default().build_storage().unwrap();
	pallet_balances::GenesisConfig::<Test> {
		balances: vec![(client(), 1000), (provider(), 100), (outsider(), 100)],
		..Default::default()
	}
	.assimilate_storage(&mut storage)
	.unwrap();
	let mut externalities: sp_io::TestExternalities = storage.into();
	externalities.execute_with(|| {
		System::set_block_number(1);
		frame_system::BlockHash::<Test>::insert(0, H256::repeat_byte(10));
	});
	externalities
}

fn register() -> [u8; 64] {
	let key = node_key();
	let message = Economy::registration_message(&provider(), &key.public().0, 0, 20);
	let proof = key.sign(&message).0;
	assert_ok!(Economy::register_provider(
		RuntimeOrigin::signed(provider()),
		key.public().0,
		20,
		proof,
	));
	proof
}

fn offer(size: u32, price: u128) {
	assert_ok!(Economy::offer_storage(
		RuntimeOrigin::signed(client()),
		provider(),
		DIGEST,
		size,
		price,
		10
	));
}

fn accept(id: u64) -> H256 {
	assert_ok!(Economy::accept_storage(RuntimeOrigin::signed(provider()), id));
	Contracts::<Test>::get(id).unwrap().challenge.unwrap()
}

fn hold(reason: HoldReason, who: &AccountId32) -> u128 {
	Balances::balance_on_hold(&reason.into(), who)
}

fn voucher(id: u64, amount: u128) -> MultiSignature {
	payer_key().sign(&Economy::voucher_message(id, amount)).into()
}

#[test]
fn registration_requires_possession_is_wallet_bound_and_rejects_replay_after_exit() {
	externalities().execute_with(|| {
		let public = node_key().public().0;
		let proof = node_key().sign(&Economy::registration_message(&provider(), &public, 0, 20)).0;
		assert_noop!(
			Economy::register_provider(RuntimeOrigin::signed(outsider()), public, 20, proof),
			Error::<Test>::InvalidNodeProof
		);
		assert_noop!(
			Economy::register_provider(RuntimeOrigin::signed(provider()), public, 1, proof),
			Error::<Test>::InvalidExpiry
		);
		register();
		assert_eq!(Providers::<Test>::get(provider()).unwrap().stake, 0);
		assert_noop!(
			Economy::register_provider(RuntimeOrigin::signed(outsider()), public, 20, proof),
			Error::<Test>::NodeKeyInUse
		);
		assert_ok!(Economy::exit_provider(RuntimeOrigin::signed(provider())));
		assert_noop!(
			Economy::register_provider(RuntimeOrigin::signed(provider()), public, 20, proof),
			Error::<Test>::InvalidNodeProof
		);
		let proof = node_key().sign(&Economy::registration_message(&provider(), &public, 1, 20)).0;
		assert_ok!(Economy::register_provider(
			RuntimeOrigin::signed(provider()),
			public,
			20,
			proof
		));
	});
}

#[test]
fn hybrid_staking_changes_capacity_and_protects_active_obligations() {
	externalities().execute_with(|| {
		register();
		offer(64, 100);
		offer(100, 200);
		assert_noop!(
			Economy::accept_storage(RuntimeOrigin::signed(provider()), 1),
			Error::<Test>::InvalidSize
		);
		assert_noop!(
			Economy::accept_storage(RuntimeOrigin::signed(outsider()), 0),
			Error::<Test>::Unauthorized
		);
		assert_eq!(Providers::<Test>::get(provider()).unwrap().active, 0);
		accept(0);
		assert_noop!(
			Economy::accept_storage(RuntimeOrigin::signed(provider()), 1),
			Error::<Test>::LimitReached
		);
		assert_ok!(Economy::set_stake(RuntimeOrigin::signed(provider()), 50));
		accept(1);
		assert_eq!(hold(HoldReason::ProviderStake, &provider()), 50);
		assert_eq!(hold(HoldReason::StorageEscrow, &client()), 300);
		assert_eq!(Providers::<Test>::get(provider()).unwrap().active, 2);
		assert_noop!(
			Economy::set_stake(RuntimeOrigin::signed(provider()), 49),
			Error::<Test>::ActiveObligations
		);
		assert_noop!(
			Economy::exit_provider(RuntimeOrigin::signed(provider())),
			Error::<Test>::ActiveObligations
		);
	});
}

#[test]
fn authorized_attestation_pays_once_after_matching_the_contract_and_preserves_supply() {
	externalities().execute_with(|| {
		register();
		offer(60, 100);
		offer(60, 120);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::root(), 0, H256::zero(), DIGEST, 60),
			Error::<Test>::NotAccepted
		);
		let challenge = accept(0);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::signed(provider()), 0, challenge, DIGEST, 60),
			DispatchError::BadOrigin
		);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::root(), 0, H256::zero(), DIGEST, 60),
			Error::<Test>::InvalidAttestation
		);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::root(), 0, challenge, [0; 32], 60),
			Error::<Test>::InvalidAttestation
		);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::root(), 0, challenge, DIGEST, 61),
			Error::<Test>::InvalidAttestation
		);
		System::set_block_number(13);
		assert_ok!(Economy::attest_storage(RuntimeOrigin::root(), 0, challenge, DIGEST, 60));
		assert_eq!(Balances::free_balance(provider()), 200);
		assert_eq!(Balances::total_issuance(), 1200);
		assert_eq!(hold(HoldReason::StorageEscrow, &client()), 120);
		assert_eq!(Providers::<Test>::get(provider()).unwrap().active, 0);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::root(), 0, challenge, DIGEST, 60),
			Error::<Test>::UnknownContract
		);
		assert_ok!(Economy::refund_storage(RuntimeOrigin::signed(client()), 1));
		assert_eq!(Balances::free_balance(client()), 900);
		assert!(!OpenContracts::<Test>::contains_key(client()));
	});
}

#[test]
fn expired_storage_releases_the_original_client_escrow_and_provider_can_exit() {
	externalities().execute_with(|| {
		register();
		assert_ok!(Economy::set_stake(RuntimeOrigin::signed(provider()), 50));
		offer(60, 100);
		let challenge = accept(0);
		System::set_block_number(13);
		assert_noop!(
			Economy::refund_storage(RuntimeOrigin::signed(client()), 0),
			Error::<Test>::NotExpired
		);
		System::set_block_number(14);
		assert_noop!(
			Economy::attest_storage(RuntimeOrigin::root(), 0, challenge, DIGEST, 60),
			Error::<Test>::Expired
		);
		assert_noop!(
			Economy::refund_storage(RuntimeOrigin::signed(outsider()), 0),
			Error::<Test>::Unauthorized
		);
		assert_ok!(Economy::refund_storage(RuntimeOrigin::signed(provider()), 0));
		assert_eq!(Balances::free_balance(client()), 1000);
		assert_eq!(hold(HoldReason::StorageEscrow, &client()), 0);
		assert_ok!(Economy::exit_provider(RuntimeOrigin::signed(provider())));
		assert_eq!(Balances::free_balance(provider()), 100);
		assert!(!NodeOwners::<Test>::contains_key(node_key().public().0));
	});
}

#[test]
fn vouchers_are_bound_to_chain_channel_and_payer_and_only_pay_the_delta() {
	externalities().execute_with(|| {
		assert_ok!(Economy::open_channel(RuntimeOrigin::signed(client()), provider(), 200, 10));
		assert_ok!(Economy::open_channel(RuntimeOrigin::signed(client()), outsider(), 50, 11));
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(outsider()), 0, 60, voucher(0, 60)),
			Error::<Test>::Unauthorized
		);
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 70, voucher(0, 60)),
			Error::<Test>::InvalidVoucher
		);
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 60, voucher(1, 60)),
			Error::<Test>::InvalidVoucher
		);
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 201, voucher(0, 201)),
			Error::<Test>::InvalidAmount
		);
		let old = voucher(0, 60);
		frame_system::BlockHash::<Test>::insert(0, H256::repeat_byte(11));
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 60, old),
			Error::<Test>::InvalidVoucher
		);
		assert_ok!(Economy::redeem_voucher(
			RuntimeOrigin::signed(provider()),
			0,
			60,
			voucher(0, 60)
		));
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 60, voucher(0, 60)),
			Error::<Test>::InvalidAmount
		);
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 1, voucher(0, 1)),
			Error::<Test>::InvalidAmount
		);
		assert_ok!(Economy::redeem_voucher(
			RuntimeOrigin::signed(provider()),
			0,
			90,
			voucher(0, 90)
		));
		assert_eq!(Balances::free_balance(provider()), 190);
		assert_eq!(hold(HoldReason::ChannelEscrow, &client()), 160);
		System::set_block_number(10);
		assert_noop!(
			Economy::close_channel(RuntimeOrigin::signed(client()), 0),
			Error::<Test>::NotExpired
		);
		System::set_block_number(11);
		assert_noop!(
			Economy::redeem_voucher(RuntimeOrigin::signed(provider()), 0, 100, voucher(0, 100)),
			Error::<Test>::Expired
		);
		assert_ok!(Economy::close_channel(RuntimeOrigin::signed(client()), 0));
		assert_eq!(hold(HoldReason::ChannelEscrow, &client()), 50);
		assert_eq!(Balances::free_balance(client()), 860);
		assert_eq!(Balances::total_issuance(), 1200);
		assert_ok!(Economy::redeem_voucher(
			RuntimeOrigin::signed(outsider()),
			1,
			50,
			voucher(1, 50)
		));
		assert!(!Channels::<Test>::contains_key(1));
		assert!(!OpenChannels::<Test>::contains_key(client()));
	});
}

#[test]
fn failed_escrow_leaves_ids_counts_and_balances_unchanged() {
	externalities().execute_with(|| {
		register();
		assert!(Economy::offer_storage(
			RuntimeOrigin::signed(client()),
			provider(),
			DIGEST,
			60,
			2000,
			10
		)
		.is_err());
		assert_eq!(NextId::<Test>::get(), 0);
		assert_eq!(hold(HoldReason::StorageEscrow, &client()), 0);
		assert!(!OpenContracts::<Test>::contains_key(client()));
		NextId::<Test>::put(u64::MAX);
		assert_noop!(
			Economy::open_channel(RuntimeOrigin::signed(client()), provider(), 50, 10),
			Error::<Test>::Arithmetic
		);
	});
}

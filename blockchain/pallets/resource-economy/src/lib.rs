#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub use pallet::*;

#[cfg(test)]
mod tests;

#[frame_support::pallet]
pub mod pallet {
	use alloc::vec::Vec;
	use codec::Encode;
	use frame_support::{
		pallet_prelude::*,
		traits::{
			fungible::{hold::Mutate, Inspect},
			tokens::{Fortitude, Precision, Restriction},
		},
		transactional,
	};
	use frame_system::pallet_prelude::*;
	use sp_core::ed25519;
	use sp_runtime::traits::{CheckedAdd, CheckedSub, Hash, Verify, Zero};

	const REGISTRATION_DOMAIN: &[u8; 35] = b"anonchamed/resource-registration/v1";
	const VOUCHER_DOMAIN: &[u8; 30] = b"anonchamed/resource-voucher/v1";

	#[pallet::pallet]
	pub struct Pallet<T>(_);

	#[pallet::config]
	pub trait Config: frame_system::Config<RuntimeEvent: From<Event<Self>>> {
		type RuntimeHoldReason: Parameter + Member + MaxEncodedLen + Copy + From<HoldReason>;
		type Currency: Mutate<Self::AccountId, Balance = u128, Reason = Self::RuntimeHoldReason>;
		type VerifierOrigin: EnsureOrigin<Self::RuntimeOrigin>;
		type VoucherSignature: Parameter
			+ Verify<Signer: sp_runtime::traits::IdentifyAccount<AccountId = Self::AccountId>>;
		type StakeThreshold: Get<u128>;
		type UnstakedContracts: Get<u32>;
		type StakedContracts: Get<u32>;
		type UnstakedObjectBytes: Get<u32>;
		type StakedObjectBytes: Get<u32>;
		type MaxOpenPerAccount: Get<u32>;
		type MaxLifetime: Get<BlockNumberFor<Self>>;
		type GracePeriod: Get<BlockNumberFor<Self>>;
		type DevelopmentWeight: Get<Weight>;
	}

	#[pallet::composite_enum]
	pub enum HoldReason {
		#[codec(index = 0)]
		ProviderStake,
		#[codec(index = 1)]
		StorageEscrow,
		#[codec(index = 2)]
		ChannelEscrow,
	}

	#[derive(
		Clone, Encode, Decode, DecodeWithMemTracking, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen,
	)]
	pub struct Provider {
		pub node_key: [u8; 32],
		pub stake: u128,
		pub active: u32,
	}

	#[derive(
		Clone, Encode, Decode, DecodeWithMemTracking, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen,
	)]
	pub struct Contract<AccountId, BlockNumber, Hash> {
		pub client: AccountId,
		pub provider: AccountId,
		pub node_key: [u8; 32],
		pub content: [u8; 32],
		pub bytes: u32,
		pub price: u128,
		pub deadline: BlockNumber,
		pub grace_end: BlockNumber,
		pub challenge: Option<Hash>,
	}

	#[derive(
		Clone, Encode, Decode, DecodeWithMemTracking, PartialEq, Eq, Debug, TypeInfo, MaxEncodedLen,
	)]
	pub struct Channel<AccountId, BlockNumber> {
		pub payer: AccountId,
		pub payee: AccountId,
		pub deposit: u128,
		pub paid: u128,
		pub expires: BlockNumber,
	}

	type ContractOf<T> = Contract<
		<T as frame_system::Config>::AccountId,
		BlockNumberFor<T>,
		<T as frame_system::Config>::Hash,
	>;
	type ChannelOf<T> = Channel<<T as frame_system::Config>::AccountId, BlockNumberFor<T>>;

	#[pallet::storage]
	pub type Providers<T: Config> = StorageMap<_, Blake2_128Concat, T::AccountId, Provider>;
	#[pallet::storage]
	pub type NodeOwners<T: Config> = StorageMap<_, Blake2_128Concat, [u8; 32], T::AccountId>;
	#[pallet::storage]
	pub type RegistrationNonces<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, u64, ValueQuery>;
	#[pallet::storage]
	pub type Contracts<T: Config> = StorageMap<_, Twox64Concat, u64, ContractOf<T>>;
	#[pallet::storage]
	pub type Channels<T: Config> = StorageMap<_, Twox64Concat, u64, ChannelOf<T>>;
	#[pallet::storage]
	pub type OpenContracts<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, u32, ValueQuery>;
	#[pallet::storage]
	pub type OpenChannels<T: Config> =
		StorageMap<_, Blake2_128Concat, T::AccountId, u32, ValueQuery>;
	#[pallet::storage]
	pub type NextId<T> = StorageValue<_, u64, ValueQuery>;

	#[pallet::event]
	#[pallet::generate_deposit(pub(super) fn deposit_event)]
	pub enum Event<T: Config> {
		ProviderRegistered { provider: T::AccountId, node_key: [u8; 32] },
		ProviderExited { provider: T::AccountId },
		StakeChanged { provider: T::AccountId, stake: u128 },
		ContractOffered { id: u64, client: T::AccountId, provider: T::AccountId, price: u128 },
		ContractAccepted { id: u64, challenge: T::Hash },
		ContractSettled { id: u64, provider: T::AccountId, price: u128 },
		ContractRefunded { id: u64, client: T::AccountId, price: u128 },
		ChannelOpened { id: u64, payer: T::AccountId, payee: T::AccountId, deposit: u128 },
		VoucherRedeemed { id: u64, delta: u128, total: u128 },
		ChannelClosed { id: u64, refund: u128 },
	}

	#[pallet::error]
	pub enum Error<T> {
		NotProvider,
		ProviderExists,
		NodeKeyInUse,
		InvalidNodeProof,
		ActiveObligations,
		InvalidExpiry,
		InvalidAmount,
		InvalidSize,
		SameAccount,
		LimitReached,
		UnknownContract,
		UnknownChannel,
		Unauthorized,
		AlreadyAccepted,
		NotAccepted,
		InvalidAttestation,
		Expired,
		NotExpired,
		InvalidVoucher,
		Arithmetic,
	}

	#[pallet::call]
	impl<T: Config> Pallet<T> {
		#[pallet::call_index(0)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		pub fn register_provider(
			origin: OriginFor<T>,
			node_key: [u8; 32],
			expires: BlockNumberFor<T>,
			proof: [u8; 64],
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			ensure!(!Providers::<T>::contains_key(&who), Error::<T>::ProviderExists);
			ensure!(!NodeOwners::<T>::contains_key(node_key), Error::<T>::NodeKeyInUse);
			Self::check_expiry(expires)?;
			let nonce = RegistrationNonces::<T>::get(&who);
			let message = Self::registration_message(&who, &node_key, nonce, expires);
			ensure!(
				sp_io::crypto::ed25519_verify(
					&ed25519::Signature::from_raw(proof),
					&message,
					&ed25519::Public::from_raw(node_key)
				),
				Error::<T>::InvalidNodeProof
			);
			let next_nonce = nonce.checked_add(1).ok_or(Error::<T>::Arithmetic)?;
			RegistrationNonces::<T>::insert(&who, next_nonce);
			Providers::<T>::insert(&who, Provider { node_key, stake: 0, active: 0 });
			NodeOwners::<T>::insert(node_key, &who);
			Self::deposit_event(Event::ProviderRegistered { provider: who, node_key });
			Ok(())
		}

		#[pallet::call_index(1)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn set_stake(origin: OriginFor<T>, amount: u128) -> DispatchResult {
			let who = ensure_signed(origin)?;
			Providers::<T>::try_mutate(&who, |entry| -> DispatchResult {
				let provider = entry.as_mut().ok_or(Error::<T>::NotProvider)?;
				let reason = HoldReason::ProviderStake.into();
				if amount > provider.stake {
					T::Currency::hold(&reason, &who, amount - provider.stake)?;
				} else if amount < provider.stake {
					ensure!(provider.active == 0, Error::<T>::ActiveObligations);
					T::Currency::release(&reason, &who, provider.stake - amount, Precision::Exact)?;
				}
				provider.stake = amount;
				Ok(())
			})?;
			Self::deposit_event(Event::StakeChanged { provider: who, stake: amount });
			Ok(())
		}

		#[pallet::call_index(2)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn exit_provider(origin: OriginFor<T>) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let provider = Providers::<T>::get(&who).ok_or(Error::<T>::NotProvider)?;
			ensure!(provider.active == 0, Error::<T>::ActiveObligations);
			if provider.stake != 0 {
				T::Currency::release(
					&HoldReason::ProviderStake.into(),
					&who,
					provider.stake,
					Precision::Exact,
				)?;
			}
			Providers::<T>::remove(&who);
			NodeOwners::<T>::remove(provider.node_key);
			Self::deposit_event(Event::ProviderExited { provider: who });
			Ok(())
		}

		#[pallet::call_index(3)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn offer_storage(
			origin: OriginFor<T>,
			provider: T::AccountId,
			content: [u8; 32],
			bytes: u32,
			price: u128,
			deadline: BlockNumberFor<T>,
		) -> DispatchResult {
			let client = ensure_signed(origin)?;
			ensure!(client != provider, Error::<T>::SameAccount);
			ensure!(
				price > 0 && price >= T::Currency::minimum_balance(),
				Error::<T>::InvalidAmount
			);
			Self::check_expiry(deadline)?;
			let grace_end =
				deadline.checked_add(&T::GracePeriod::get()).ok_or(Error::<T>::Arithmetic)?;
			let registered = Providers::<T>::get(&provider).ok_or(Error::<T>::NotProvider)?;
			ensure!(bytes > 0 && bytes <= T::StakedObjectBytes::get(), Error::<T>::InvalidSize);
			let open = Self::next_open(OpenContracts::<T>::get(&client))?;
			let id = Self::next_id()?;
			T::Currency::hold(&HoldReason::StorageEscrow.into(), &client, price)?;
			Contracts::<T>::insert(
				id,
				Contract {
					client: client.clone(),
					provider: provider.clone(),
					node_key: registered.node_key,
					content,
					bytes,
					price,
					deadline,
					grace_end,
					challenge: None,
				},
			);
			OpenContracts::<T>::insert(&client, open);
			Self::deposit_event(Event::ContractOffered { id, client, provider, price });
			Ok(())
		}

		#[pallet::call_index(4)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn accept_storage(origin: OriginFor<T>, id: u64) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let mut contract = Contracts::<T>::get(id).ok_or(Error::<T>::UnknownContract)?;
			ensure!(who == contract.provider, Error::<T>::Unauthorized);
			ensure!(contract.challenge.is_none(), Error::<T>::AlreadyAccepted);
			let now = frame_system::Pallet::<T>::block_number();
			ensure!(now < contract.deadline, Error::<T>::Expired);
			let mut provider = Providers::<T>::get(&who).ok_or(Error::<T>::NotProvider)?;
			ensure!(provider.node_key == contract.node_key, Error::<T>::Unauthorized);
			let (capacity, max_bytes) = if provider.stake >= T::StakeThreshold::get() {
				(T::StakedContracts::get(), T::StakedObjectBytes::get())
			} else {
				(T::UnstakedContracts::get(), T::UnstakedObjectBytes::get())
			};
			ensure!(provider.active < capacity, Error::<T>::LimitReached);
			ensure!(contract.bytes <= max_bytes, Error::<T>::InvalidSize);
			let challenge = T::Hashing::hash_of(&(
				b"anonchamed/storage-attestation/v1",
				Self::genesis(),
				id,
				now,
				&contract,
			));
			contract.challenge = Some(challenge);
			provider.active += 1;
			Providers::<T>::insert(&who, provider);
			Contracts::<T>::insert(id, contract);
			Self::deposit_event(Event::ContractAccepted { id, challenge });
			Ok(())
		}

		/// Accept a development verifier's direct-retrieval attestation and settle once.
		#[pallet::call_index(5)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn attest_storage(
			origin: OriginFor<T>,
			id: u64,
			challenge: T::Hash,
			observed_content: [u8; 32],
			observed_bytes: u32,
		) -> DispatchResult {
			T::VerifierOrigin::ensure_origin(origin)?;
			let contract = Contracts::<T>::get(id).ok_or(Error::<T>::UnknownContract)?;
			let expected = contract.challenge.ok_or(Error::<T>::NotAccepted)?;
			ensure!(
				frame_system::Pallet::<T>::block_number() <= contract.grace_end,
				Error::<T>::Expired
			);
			ensure!(
				challenge == expected
					&& observed_content == contract.content
					&& observed_bytes == contract.bytes,
				Error::<T>::InvalidAttestation
			);
			Self::pay_held(
				HoldReason::StorageEscrow,
				&contract.client,
				&contract.provider,
				contract.price,
			)?;
			Self::remove_contract(id, &contract)?;
			Self::deposit_event(Event::ContractSettled {
				id,
				provider: contract.provider,
				price: contract.price,
			});
			Ok(())
		}

		#[pallet::call_index(6)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn refund_storage(origin: OriginFor<T>, id: u64) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let contract = Contracts::<T>::get(id).ok_or(Error::<T>::UnknownContract)?;
			if contract.challenge.is_some() {
				ensure!(
					who == contract.client || who == contract.provider,
					Error::<T>::Unauthorized
				);
				ensure!(
					frame_system::Pallet::<T>::block_number() > contract.grace_end,
					Error::<T>::NotExpired
				);
			} else {
				ensure!(who == contract.client, Error::<T>::Unauthorized);
			}
			T::Currency::release(
				&HoldReason::StorageEscrow.into(),
				&contract.client,
				contract.price,
				Precision::Exact,
			)?;
			Self::remove_contract(id, &contract)?;
			Self::deposit_event(Event::ContractRefunded {
				id,
				client: contract.client,
				price: contract.price,
			});
			Ok(())
		}

		#[pallet::call_index(7)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn open_channel(
			origin: OriginFor<T>,
			payee: T::AccountId,
			deposit: u128,
			expires: BlockNumberFor<T>,
		) -> DispatchResult {
			let payer = ensure_signed(origin)?;
			ensure!(payer != payee, Error::<T>::SameAccount);
			ensure!(
				deposit > 0 && deposit >= T::Currency::minimum_balance(),
				Error::<T>::InvalidAmount
			);
			Self::check_expiry(expires)?;
			let open = Self::next_open(OpenChannels::<T>::get(&payer))?;
			let id = Self::next_id()?;
			T::Currency::hold(&HoldReason::ChannelEscrow.into(), &payer, deposit)?;
			Channels::<T>::insert(
				id,
				Channel { payer: payer.clone(), payee: payee.clone(), deposit, paid: 0, expires },
			);
			OpenChannels::<T>::insert(&payer, open);
			Self::deposit_event(Event::ChannelOpened { id, payer, payee, deposit });
			Ok(())
		}

		#[pallet::call_index(8)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn redeem_voucher(
			origin: OriginFor<T>,
			id: u64,
			total: u128,
			signature: T::VoucherSignature,
		) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let mut channel = Channels::<T>::get(id).ok_or(Error::<T>::UnknownChannel)?;
			ensure!(who == channel.payee, Error::<T>::Unauthorized);
			ensure!(
				frame_system::Pallet::<T>::block_number() <= channel.expires,
				Error::<T>::Expired
			);
			ensure!(channel.paid < total && total <= channel.deposit, Error::<T>::InvalidAmount);
			let message = Self::voucher_message(id, total);
			ensure!(
				signature.verify(message.as_slice(), &channel.payer),
				Error::<T>::InvalidVoucher
			);
			let delta = total - channel.paid;
			Self::pay_held(HoldReason::ChannelEscrow, &channel.payer, &who, delta)?;
			Self::deposit_event(Event::VoucherRedeemed { id, delta, total });
			if total == channel.deposit {
				Self::remove_channel(id, &channel.payer)?;
				Self::deposit_event(Event::ChannelClosed { id, refund: 0 });
			} else {
				channel.paid = total;
				Channels::<T>::insert(id, channel);
			}
			Ok(())
		}

		#[pallet::call_index(9)]
		#[pallet::weight(T::DevelopmentWeight::get())]
		#[transactional]
		pub fn close_channel(origin: OriginFor<T>, id: u64) -> DispatchResult {
			let who = ensure_signed(origin)?;
			let channel = Channels::<T>::get(id).ok_or(Error::<T>::UnknownChannel)?;
			ensure!(who == channel.payer || who == channel.payee, Error::<T>::Unauthorized);
			ensure!(
				frame_system::Pallet::<T>::block_number() > channel.expires,
				Error::<T>::NotExpired
			);
			let refund = channel.deposit - channel.paid;
			T::Currency::release(
				&HoldReason::ChannelEscrow.into(),
				&channel.payer,
				refund,
				Precision::Exact,
			)?;
			Self::remove_channel(id, &channel.payer)?;
			Self::deposit_event(Event::ChannelClosed { id, refund });
			Ok(())
		}
	}

	impl<T: Config> Pallet<T> {
		fn genesis() -> T::Hash {
			frame_system::Pallet::<T>::block_hash(BlockNumberFor::<T>::zero())
		}

		pub fn registration_message(
			who: &T::AccountId,
			node_key: &[u8; 32],
			nonce: u64,
			expires: BlockNumberFor<T>,
		) -> Vec<u8> {
			(REGISTRATION_DOMAIN, Self::genesis(), who, node_key, nonce, expires).encode()
		}

		pub fn voucher_message(id: u64, total: u128) -> Vec<u8> {
			(VOUCHER_DOMAIN, Self::genesis(), id, total).encode()
		}

		fn check_expiry(expires: BlockNumberFor<T>) -> DispatchResult {
			let now = frame_system::Pallet::<T>::block_number();
			let duration = expires.checked_sub(&now).ok_or(Error::<T>::InvalidExpiry)?;
			ensure!(
				!duration.is_zero() && duration <= T::MaxLifetime::get(),
				Error::<T>::InvalidExpiry
			);
			Ok(())
		}

		fn next_id() -> Result<u64, DispatchError> {
			NextId::<T>::try_mutate(|next| {
				let id = *next;
				*next = id.checked_add(1).ok_or(Error::<T>::Arithmetic)?;
				Ok(id)
			})
		}

		fn next_open(current: u32) -> Result<u32, DispatchError> {
			ensure!(current < T::MaxOpenPerAccount::get(), Error::<T>::LimitReached);
			Ok(current + 1)
		}

		fn pay_held(
			reason: HoldReason,
			from: &T::AccountId,
			to: &T::AccountId,
			amount: u128,
		) -> DispatchResult {
			T::Currency::transfer_on_hold(
				&reason.into(),
				from,
				to,
				amount,
				Precision::Exact,
				Restriction::Free,
				Fortitude::Polite,
			)?;
			Ok(())
		}

		fn remove_contract(id: u64, contract: &ContractOf<T>) -> DispatchResult {
			let open = OpenContracts::<T>::get(&contract.client)
				.checked_sub(1)
				.ok_or(Error::<T>::Arithmetic)?;
			if open == 0 {
				OpenContracts::<T>::remove(&contract.client);
			} else {
				OpenContracts::<T>::insert(&contract.client, open);
			}
			if contract.challenge.is_some() {
				Providers::<T>::try_mutate(&contract.provider, |entry| -> DispatchResult {
					let provider = entry.as_mut().ok_or(Error::<T>::NotProvider)?;
					provider.active =
						provider.active.checked_sub(1).ok_or(Error::<T>::Arithmetic)?;
					Ok(())
				})?;
			}
			Contracts::<T>::remove(id);
			Ok(())
		}

		fn remove_channel(id: u64, payer: &T::AccountId) -> DispatchResult {
			let open =
				OpenChannels::<T>::get(payer).checked_sub(1).ok_or(Error::<T>::Arithmetic)?;
			if open == 0 {
				OpenChannels::<T>::remove(payer);
			} else {
				OpenChannels::<T>::insert(payer, open);
			}
			Channels::<T>::remove(id);
			Ok(())
		}
	}
}

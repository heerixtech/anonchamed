//! Bounded authority management for the private four-validator rehearsal.

pub use pallet::*;

#[frame_support::pallet]
pub mod pallet {
	use alloc::vec::Vec;
	use frame_support::{pallet_prelude::*, traits::ConstU32, weights::Weight};
	use frame_system::{ensure_root, pallet_prelude::*};
	use pallet_session::{SessionManager, ShouldEndSession};
	use sp_consensus_aura::sr25519::AuthorityId as AuraId;

	use crate::{AccountId, SessionKeys};

	const VALIDATORS: usize = 4;
	const SESSION_BLOCKS: u32 = 6;
	type Roster<T> = BoundedVec<<T as frame_system::Config>::AccountId, ConstU32<4>>;

	#[pallet::config]
	pub trait Config:
		frame_system::Config<AccountId = AccountId>
		+ pallet_session::Config<ValidatorId = AccountId, Keys = SessionKeys>
		+ pallet_aura::Config<AuthorityId = AuraId>
		+ pallet_grandpa::Config
	{
	}

	#[pallet::pallet]
	pub struct Pallet<T>(_);

	/// Absent until the existing authority set has been associated with validator accounts.
	#[pallet::storage]
	pub type DesiredRoster<T: Config> = StorageValue<_, Roster<T>>;

	#[pallet::error]
	pub enum Error<T> {
		AlreadyInitialized,
		NotInitialized,
		InvalidRoster,
		MissingKeys,
		AuthorityMismatch,
		GrandpaTransitionPending,
		RosterChangePending,
	}

	#[pallet::call]
	impl<T: Config> Pallet<T> {
		/// Bind the existing authority set to accounts that have registered its session keys.
		#[pallet::call_index(0)]
		#[pallet::weight(Weight::from_parts(150_000_000, 32_768).saturating_add(T::DbWeight::get().reads_writes(12, 3)))]
		pub fn bootstrap(origin: OriginFor<T>, roster: Roster<T>) -> DispatchResult {
			ensure_root(origin)?;
			ensure!(
				!DesiredRoster::<T>::exists(),
				Error::<T>::AlreadyInitialized
			);
			ensure!(
				pallet_grandpa::Pallet::<T>::current_set_id() == 0
					&& pallet_grandpa::Pallet::<T>::pending_change().is_none()
					&& pallet_grandpa::Pallet::<T>::stalled().is_none()
					&& matches!(
						pallet_grandpa::Pallet::<T>::state(),
						pallet_grandpa::StoredState::Live
					),
				Error::<T>::GrandpaTransitionPending
			);
			let keys = Self::registered_keys(&roster)?;
			ensure!(
				pallet_aura::Authorities::<T>::get()
					.iter()
					.eq(keys.iter().map(|(_, key)| &key.aura))
					&& pallet_grandpa::Pallet::<T>::grandpa_authorities()
						.into_iter()
						.eq(keys.iter().map(|(_, key)| (key.grandpa.clone(), 1))),
				Error::<T>::AuthorityMismatch
			);
			pallet_session::Validators::<T>::put(roster.to_vec());
			pallet_session::QueuedKeys::<T>::put(keys);
			DesiredRoster::<T>::put(roster);
			Ok(())
		}

		/// Queue one account replacement for a subsequent session.
		#[pallet::call_index(1)]
		#[pallet::weight(Weight::from_parts(150_000_000, 32_768).saturating_add(T::DbWeight::get().reads_writes(6, 1)))]
		pub fn schedule_roster(origin: OriginFor<T>, roster: Roster<T>) -> DispatchResult {
			ensure_root(origin)?;
			let current = DesiredRoster::<T>::get().ok_or(Error::<T>::NotInitialized)?;
			ensure!(
				pallet_session::Pallet::<T>::validators() == current.as_slice(),
				Error::<T>::RosterChangePending
			);
			Self::registered_keys(&roster)?;
			ensure!(
				current
					.iter()
					.zip(&roster)
					.filter(|(old, new)| old != new)
					.count()
					== 1,
				Error::<T>::InvalidRoster
			);
			DesiredRoster::<T>::put(roster);
			Ok(())
		}
	}

	impl<T: Config> Pallet<T> {
		fn registered_keys(
			roster: &Roster<T>,
		) -> Result<Vec<(T::AccountId, SessionKeys)>, Error<T>> {
			ensure!(roster.len() == VALIDATORS, Error::<T>::InvalidRoster);
			let mut registered = Vec::with_capacity(VALIDATORS);
			for (index, account) in roster.iter().enumerate() {
				ensure!(
					!roster[..index].contains(account),
					Error::<T>::InvalidRoster
				);
				let keys = pallet_session::Pallet::<T>::load_keys(account)
					.ok_or(Error::<T>::MissingKeys)?;
				registered.push((account.clone(), keys));
			}
			Ok(registered)
		}
	}

	impl<T: Config> ShouldEndSession<BlockNumberFor<T>> for Pallet<T> {
		fn should_end_session(block: BlockNumberFor<T>) -> bool {
			block % BlockNumberFor::<T>::from(SESSION_BLOCKS) == BlockNumberFor::<T>::from(0u32)
				&& DesiredRoster::<T>::get()
					.is_some_and(|roster| Self::registered_keys(&roster).is_ok())
		}
	}

	impl<T: Config> SessionManager<T::AccountId> for Pallet<T> {
		fn new_session(_: u32) -> Option<Vec<T::AccountId>> {
			let roster = DesiredRoster::<T>::get()?;
			(pallet_session::Pallet::<T>::validators() != roster.as_slice())
				.then(|| roster.into_inner())
		}

		fn start_session(_: u32) {}
		fn end_session(_: u32) {}
	}
}

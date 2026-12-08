use crate::{mock::*, CounterByAccount, Error, Event, Something};
use frame_support::{assert_noop, assert_ok};
use sp_runtime::DispatchError;

#[test]
fn it_works_for_default_value() {
	new_test_ext().execute_with(|| {
		// Go past genesis block so events get deposited
		System::set_block_number(1);
		// Dispatch a signed extrinsic.
		assert_ok!(Template::do_something(RuntimeOrigin::signed(1), 42));
		// Read pallet storage and assert an expected result.
		assert_eq!(Something::<Test>::get(), Some(42));
		// Assert that the correct event was deposited
		System::assert_last_event(Event::SomethingStored { something: 42, who: 1 }.into());
	});
}

#[test]
fn correct_error_for_none_value() {
	new_test_ext().execute_with(|| {
		// Ensure the expected error is thrown when no value is present.
		assert_noop!(Template::cause_error(RuntimeOrigin::signed(1)), Error::<Test>::NoneValue);
	});
}

#[test]
fn increments_only_the_signing_accounts_counter_and_emits_an_event() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);
		assert_eq!(CounterByAccount::<Test>::get(1), 0);
		assert_eq!(CounterByAccount::<Test>::get(2), 0);
		assert_ok!(Template::do_something(RuntimeOrigin::signed(2), 42));

		assert_ok!(Template::increment_counter(RuntimeOrigin::signed(1)));
		System::assert_last_event(Event::CounterIncremented { who: 1, value: 1 }.into());
		assert_ok!(Template::increment_counter(RuntimeOrigin::signed(1)));
		assert_ok!(Template::increment_counter(RuntimeOrigin::signed(2)));
		System::assert_last_event(Event::CounterIncremented { who: 2, value: 1 }.into());

		assert_eq!(CounterByAccount::<Test>::get(1), 2);
		assert_eq!(CounterByAccount::<Test>::get(2), 1);
		assert_eq!(Something::<Test>::get(), Some(42));
	});
}

#[test]
fn rejects_unsigned_and_root_origins() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);
		assert_noop!(Template::increment_counter(RuntimeOrigin::none()), DispatchError::BadOrigin);
		assert_noop!(Template::increment_counter(RuntimeOrigin::root()), DispatchError::BadOrigin);
	});
}

#[test]
fn overflow_preserves_the_counter_and_emits_no_event() {
	new_test_ext().execute_with(|| {
		System::set_block_number(1);
		CounterByAccount::<Test>::insert(1, u32::MAX);
		assert_noop!(
			Template::increment_counter(RuntimeOrigin::signed(1)),
			Error::<Test>::StorageOverflow
		);
		assert_eq!(CounterByAccount::<Test>::get(1), u32::MAX);
		assert!(System::events().is_empty());
	});
}

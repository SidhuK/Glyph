use std::{
    cell::Cell,
    error::Error,
    fmt,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Mutex, MutexGuard, TryLockError},
    thread,
    time::{Duration, Instant},
};

const LONGEST_LOCK: Duration = Duration::from_millis(200);
const LOCK_PAUSE: Duration = Duration::from_millis(1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panic {
    EndsTheApp,
    IsCaught,
    WasReported,
}

thread_local! {
    static NEXT: Cell<Panic> = const { Cell::new(Panic::EndsTheApp) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panicked;

impl fmt::Display for Panicked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Glyph ran into a problem it did not expect")
    }
}

impl Error for Panicked {}

impl From<Panicked> for String {
    fn from(panicked: Panicked) -> Self {
        panicked.to_string()
    }
}

pub fn contained<T>(work: impl FnOnce() -> T) -> Result<T, Panicked> {
    let outside = NEXT.replace(Panic::IsCaught);
    let result = catch_unwind(AssertUnwindSafe(work));
    NEXT.set(outside);
    result.map_err(|_| Panicked)
}

pub(super) fn ends_the_app() -> bool {
    match NEXT.get() {
        Panic::IsCaught => {
            NEXT.set(Panic::WasReported);
            false
        }
        Panic::EndsTheApp | Panic::WasReported => true,
    }
}

pub fn lock_soon<T>(mutex: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    let deadline = Instant::now() + LONGEST_LOCK;
    loop {
        match mutex.try_lock() {
            Ok(held) => return Some(held),
            Err(TryLockError::Poisoned(held)) => return Some(held.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => return None,
            Err(TryLockError::WouldBlock) => thread::sleep(LOCK_PAUSE),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        static SEEN: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }

    struct PanicsOnDrop;

    impl Drop for PanicsOnDrop {
        fn drop(&mut self) {
            let _ = catch_unwind(|| panic!("while cleaning up"));
        }
    }

    #[test]
    fn a_lock_held_by_a_stopped_thread_is_given_up() {
        let mutex = Mutex::new(1);
        let held = mutex.lock().unwrap();
        thread::scope(|scope| {
            scope.spawn(|| assert!(lock_soon(&mutex).is_none()));
        });
        drop(held);
        assert_eq!(lock_soon(&mutex).as_deref(), Some(&1));
    }

    #[test]
    fn only_the_first_panic_of_contained_work_is_known_to_be_caught() {
        std::panic::set_hook(Box::new(|_| {
            SEEN.with_borrow_mut(|seen| seen.push(ends_the_app()));
        }));
        let seen = || SEEN.take();
        assert_eq!(contained(|| 1), Ok(1));
        assert_eq!(contained(|| -> u8 { panic!("a bad file") }), Err(Panicked));
        assert_eq!(seen(), [false]);
        let inner = contained(|| {
            let inner = contained(|| -> u8 { panic!("inside") });
            assert_eq!(inner, Err(Panicked));
            panic!("outside")
        });
        assert_eq!(inner, Err::<(), _>(Panicked));
        assert_eq!(seen(), [false, false]);
        let twice = contained(|| {
            let _cleanup = PanicsOnDrop;
            panic!("first")
        });
        assert_eq!(twice, Err::<(), _>(Panicked));
        assert_eq!(seen(), [false, true]);
        let _ = catch_unwind(|| panic!("nothing holds this one"));
        assert_eq!(seen(), [true]);
        drop(std::panic::take_hook());
    }
}

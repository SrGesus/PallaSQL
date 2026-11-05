
pub mod fx_hash;
pub mod smallbox;

/// `panic!()` in debug builds, optimization hint in release.
#[macro_export]
macro_rules! debug_unreachable {
    () => {
        debug_unreachable!("entered unreachable code")
    };
    ($e:expr) => {
        if cfg!(debug_assertions) {
            panic!($e);
        } else {
            unsafe { std::hint::unreachable_unchecked() }
        }
    };
}

//! The launcher's entry points for a Blood `main` (docs/blood-migration.md, phase 0). Part of the
//! app only with the feature `blood-host`, which no normal build turns on.

/// Runs the whole launcher; 101 (Rust's own code for it) when it ended in a panic, which must not
/// cross into Blood.
#[no_mangle]
pub extern "C" fn larp_run() -> u8 {
    match std::panic::catch_unwind(crate::main) {
        Ok(()) => 0,
        Err(_) => 101,
    }
}

/// Does what `spawn_job` does with a job that panics, on the same thread pool and through the same
/// `run_caught`. 0: the panic became an error text and the program went on, 1: it did not.
#[no_mangle]
pub extern "C" fn larp_panic_check() -> u8 {
    let job = tauri::async_runtime::spawn_blocking(|| crate::run_caught::<()>("en", || panic!("gate 1 test panic")));
    let caught = matches!(tauri::async_runtime::block_on(job), Ok(Err(text)) if text.contains("gate 1 test panic"));
    // and once more from the runtime itself: an index error instead of `panic!`
    let empty: Vec<u8> = Vec::new();
    let index = crate::run_caught("en", || Ok(empty[std::hint::black_box(3)]));
    u8::from(!(caught && index.is_err()))
}

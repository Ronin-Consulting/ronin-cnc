//! Game entry points

use std::ffi::CString;
use std::os::raw::{c_char, c_int};

extern "C" {
    /// Red Alert main entry point
    pub fn ra_game_main(argc: c_int, argv: *const *const c_char) -> c_int;
}

/// Convert Rust args to C-style argc/argv
pub fn args_to_c() -> (c_int, Vec<*const c_char>, Vec<CString>) {
    let args: Vec<CString> = std::env::args()
        .map(|arg| CString::new(arg).unwrap())
        .collect();

    let argv: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();

    let argc = argv.len() as c_int;

    (argc, argv, args) // Return args to keep CStrings alive
}

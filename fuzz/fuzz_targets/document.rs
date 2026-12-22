#![no_main]
libfuzzer_sys::fuzz_target!(|input: &str| openctx::fuzzing::document(input));

// Exercise the same policy used by native startup without building upstream's
// unrelated font/headless unit tests, which require Zed-only font fixtures.
#[path = "../src/native_context/policy.rs"]
mod policy;

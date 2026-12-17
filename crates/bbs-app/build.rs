const STACK_FOR_NESTED_ELEMENTS: usize = 8 * 1024 * 1024;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo::rustc-link-arg=/STACK:{STACK_FOR_NESTED_ELEMENTS}");
    }
}

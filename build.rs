fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::metadata=source={dir}/src/topcoat");
    println!("cargo::rerun-if-changed=build.rs");
}

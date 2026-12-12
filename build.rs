fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::metadata=source={dir}/src/topcoat");
    println!("cargo::metadata=dioxus={dir}/src/dioxus");
    println!("cargo::rerun-if-changed=build.rs");
}

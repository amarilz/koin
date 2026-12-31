fn main() {
    println!("cargo:rerun-if-changed=VERSION");
    assert_eq!(
        include_str!("VERSION").trim(),
        env!("CARGO_PKG_VERSION"),
        "Run npm run sync-version after updating VERSION"
    );
}

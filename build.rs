fn main() {
    println!("cargo:rerun-if-changed=VERSION");
    assert_eq!(
        include_str!("VERSION").trim(),
        env!("CARGO_PKG_VERSION"),
        "Run python3 scripts/sync-version.py after updating VERSION"
    );
}

use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf, process::Command};

const REVISION: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";

fn main() {
    println!("cargo:rerun-if-changed=VERSION");
    assert_eq!(
        include_str!("VERSION").trim(),
        env!("CARGO_PKG_VERSION"),
        "Run npm run sync-version after updating VERSION"
    );
    println!("cargo:rerun-if-env-changed=KOIN_MODEL_DIR");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, hash) in [
        (
            "en-es-it-pt.tzf.gz",
            "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
        ),
        (
            "silero_vad.onnx.gz",
            "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
        ),
        (
            "tinylid.bin.gz",
            "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79",
        ),
    ] {
        let path = out.join(name);
        if path.exists() && matches_hash(&path, hash) {
            continue;
        }
        let temporary = out.join(format!("{name}.part"));
        if let Some(dir) = env::var_os("KOIN_MODEL_DIR") {
            fs::copy(PathBuf::from(dir).join(name), &temporary).expect("Cannot copy TinyASR model");
        } else {
            let url = format!(
                "https://raw.githubusercontent.com/dkaraush/tinyasr/{REVISION}/models/{name}"
            );
            let status = Command::new("curl")
                .args(["-fsSL", "--retry", "3", "--output"])
                .arg(&temporary)
                .arg(url)
                .status()
                .expect("Install curl to download TinyASR models");
            assert!(status.success(), "Cannot download {name}");
        }
        assert!(
            matches_hash(&temporary, hash),
            "Invalid TinyASR model checksum: {name}"
        );
        fs::rename(temporary, path).unwrap();
    }
}

fn matches_hash(path: &std::path::Path, expected: &str) -> bool {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap())) == expected
}

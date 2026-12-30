//! The libraries of the engine that a build may use. They come from the makers of the crate "sherpa-onnx", which loads them
//! without a check. So our build looks at each of them first. It reads this file too.

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// The first library that is missing or not the one we know.
pub fn wrong(files: &EngineFiles, folder: &Path) -> Option<&'static str> {
    let mut known = files.files.iter();
    let known = known.find(|(name, sha256)| !is(&folder.join(name), sha256).unwrap_or(false));
    known.map(|(name, _)| *name)
}

pub fn is(file: &Path, sha256: &str) -> io::Result<bool> {
    let mut file = File::open(file)?;
    let (mut hash, mut some) = (Sha256::new(), vec![0; 1024 * 1024]);
    loop {
        match file.read(&mut some)? {
            0 => return Ok(hex(&hash.finalize()) == sha256),
            count => hash.update(&some[..count]),
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub struct EngineFiles {
    /// As Cargo calls the system and the processor.
    pub target: (&'static str, &'static str),
    pub archive: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub inside: &'static str,
    pub unpacked: u64,
    /// Each library with its SHA-256.
    pub files: [(&'static str, &'static str); 15],
}

pub const ENGINE_FILES: [EngineFiles; 2] = [MAC, WINDOWS];

pub const MAC: EngineFiles = EngineFiles {
    target: ("macos", "aarch64"),
    archive: "sherpa-onnx-v2.0.4-osx-arm64-static-lib.tar.bz2",
    size: 23_021_987,
    sha256: "9ad41dac6b0dec78a6750a494eb596c9eadce91e0f232bfe1b361b1ced7cd25e",
    inside: "sherpa-onnx-v2.0.4-osx-arm64-static-lib/lib",
    unpacked: 106_000_000,
    files: [
        (
            "libsherpa-onnx-c-api.a",
            "1da6233c026366e6be165ddbe28a46f98a231485738faa2c7b1377b217b107ee",
        ),
        (
            "libsherpa-onnx-core.a",
            "d88de311e412e56a714117fbf8d8424d7c067e4210dcdbf20b03709f31d97f72",
        ),
        (
            "libkaldi-hmm-gmm-core.a",
            "d68db0f09dec9d6b61e609e12b7605fa36ee9e102a0f588047bc3dd93c664fe6",
        ),
        (
            "libkaldi-native-io-core.a",
            "7beb40f905cf8db307d42e4392a9be0a58990d4aa6dae06dcca5c6819aa283d3",
        ),
        (
            "libkaldi-decoder-core.a",
            "0e4bd18b01abe8da92a1cc5ecdd63e0e758efa78a8338677407f9edcc8c37914",
        ),
        (
            "libsherpa-onnx-kaldifst-core.a",
            "c8d8e179b1c2dadabb6f37f4e7623d15ec58796495d667b2a58feadd4b65f441",
        ),
        (
            "libsherpa-onnx-fstfar.a",
            "bf0b672f2fb1a62cc465f9801be3f23e13268cfba5ca63d8b53cc5b9e95b2b66",
        ),
        (
            "libsherpa-onnx-fstlookahead.a",
            "e20e400dca522fb9ac0d2701da5d7fcfe6fdaf7f862853710ac02645331d4a65",
        ),
        (
            "libsherpa-onnx-fstngram.a",
            "7943ed13e7c48a4b2bcf6a90617b495a4d0bca8151c4514dc3f4c673a59c5293",
        ),
        (
            "libsherpa-onnx-fst.a",
            "b647525a0c06fe01a609ee97dd18c6ebf9bf66a9582e4bf7082c1796463fac34",
        ),
        (
            "libkaldi-native-fbank-core.a",
            "167c0edf0ab4edd4b98971a257eeb67ba19573bdb721450e2cedf00fe6e400d3",
        ),
        (
            "libkissfft-float.a",
            "5f065b10ac98d0337fdda240bf034de0a0472fb0676e3a71daacd6710a676d11",
        ),
        (
            "libonnxruntime.a",
            "589e781d544d85267be5d7e74eae68fddd40ba41bf27e9961f867378170f8802",
        ),
        (
            "libssentencepiece_core.a",
            "aad8f39bdb63532e0be9eb0a5a9ffd9eb56d0d50c5c0115d761d0bf22a4828f6",
        ),
        (
            "libutf8proc.a",
            "880caae7867fb90887731b5e7015a1de86c37db8cedbbdec77bca6901fcc715e",
        ),
    ],
};

/// Made for programs that bring the C library of the system along ("crt-static").
pub const WINDOWS: EngineFiles = EngineFiles {
    target: ("windows", "x86_64"),
    archive: "sherpa-onnx-v2.0.4-win-x64-static-MT-Release-lib.tar.bz2",
    size: 130_405_260,
    sha256: "e20324f24f74efd6977b7b17bd21f0304e019c49f57f03fc81b40302c29a2be3",
    inside: "sherpa-onnx-v2.0.4-win-x64-static-MT-Release-lib/lib",
    unpacked: 1_113_000_000,
    files: [
        (
            "sherpa-onnx-c-api.lib",
            "19a5265cb6e3628265648a599451b11b2250c250e4fc47c8c472127c71c2834d",
        ),
        (
            "sherpa-onnx-core.lib",
            "f5dc4fff0dea2cae7511874eec28b5041513b4d5eababa12f27e06419f7ac646",
        ),
        (
            "kaldi-hmm-gmm-core.lib",
            "5c7b5218f3a3ec345e01d2133514ca28c176557a9a294bba08c8f922c48ac403",
        ),
        (
            "kaldi-native-io-core.lib",
            "3398511e877dc084e26f7c7bf442651e03f0e769074b7807d8d5c7915ddce086",
        ),
        (
            "kaldi-decoder-core.lib",
            "b27dc17eb795495ff285e5b27c09818a8059a79a6d9ba1f7848453959e34415e",
        ),
        (
            "sherpa-onnx-kaldifst-core.lib",
            "988d719f3902733539ae7d8b110747392ba258f8b00b5c63768dffe75b267d51",
        ),
        (
            "sherpa-onnx-fstfar.lib",
            "f7255a7a34f59186c7e42882fc3c30b5a760160b923db48e538ca9b1f16cd2c1",
        ),
        (
            "sherpa-onnx-fstlookahead.lib",
            "fe817be1270699550322990aa257b117c0f0e53edd91febd249cc1c2b44dd72e",
        ),
        (
            "sherpa-onnx-fstngram.lib",
            "aa6a25fb2a805bba0bf7cdb1b2b99ced5a63ffb18cdab4229d3fe42052946b7d",
        ),
        (
            "sherpa-onnx-fst.lib",
            "cb10897d4cd25a87b8ede049b9f81971de149bec43a9f562f6b698356d84294e",
        ),
        (
            "kaldi-native-fbank-core.lib",
            "f7e610092aaebca7f77171ca0923795abd957f1b81806082e16b382333122862",
        ),
        (
            "kissfft-float.lib",
            "fc7ac703611d5cb5c6f8d0cd7d249626a1cda95b00851b52ab9a0351d1433445",
        ),
        (
            "onnxruntime.lib",
            "27f6f652f1e297b107f7a350d03d56f915351ef0dca90d1e2153cb3af39c3b0d",
        ),
        (
            "ssentencepiece_core.lib",
            "101decf28a882613e36b0fdfd78e6eafeba16e73eb4c47011304a7f98d2c6c9d",
        ),
        (
            "utf8proc.lib",
            "4502fe7851c5e15e95e60576378cb470eb0834c973df95f5549e5d1e28ea2b6a",
        ),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_library_that_is_missing_or_changed_never_gets_into_a_build() {
        let folder = tempfile::tempdir().unwrap();
        let mut files = MAC;
        for (name, sha256) in &mut files.files {
            fs::write(folder.path().join(*name), *name).unwrap();
            *sha256 = hex(&Sha256::digest(*name)).leak();
        }
        assert_eq!(wrong(&files, folder.path()), None);
        let (last, _) = files.files[14];
        fs::write(folder.path().join(last), "another").unwrap();
        assert_eq!(wrong(&files, folder.path()), Some(last));
        fs::remove_file(folder.path().join(files.files[3].0)).unwrap();
        assert_eq!(wrong(&files, folder.path()), Some(files.files[3].0));
        assert_eq!(wrong(&WINDOWS, folder.path()), Some(WINDOWS.files[0].0));
    }
}

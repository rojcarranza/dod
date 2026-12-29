//! Which files a compiler, linker or packager wrote: by the bytes they start with, whatever they
//! are called, or by a name that only built files have.

const STARTS: &[(&[u8], &str)] = &[
    (b"\x7fELF", "an ELF program or library"),
    (b"\xfe\xed\xfa\xce", "a Mach-O program or library"),
    (b"\xfe\xed\xfa\xcf", "a Mach-O program or library"),
    (b"\xce\xfa\xed\xfe", "a Mach-O program or library"),
    (b"\xcf\xfa\xed\xfe", "a Mach-O program or library"),
    // A Java class starts with the same four bytes as a Mach-O file for several processors.
    (b"\xca\xfe\xba\xbe", "a Java class or a Mach-O program"),
    (b"\xca\xfe\xba\xbf", "a Mach-O program or library"),
    (b"!<arch>\n", "a library archive or package"),
    (b"!<thin>\n", "a library archive"),
    (b"\0asm", "a WebAssembly module"),
    (b"BC\xc0\xde", "LLVM bitcode"),
    (b"\xed\xab\xee\xdb", "an RPM package"),
    (b"rust\0\0\0", "Rust metadata"),
];

/// Text may have such a name too, as an `.obj` of a 3D shape does, so the content has to hold a
/// zero byte as well.
const EXTENSIONS: &[&str] = &[
    "a",
    "aab",
    "aar",
    "apk",
    "appimage",
    "beam",
    "class",
    "com",
    "crx",
    "deb",
    "dll",
    "dmg",
    "dylib",
    "ear",
    "egg",
    "elc",
    "elf",
    "exe",
    "gch",
    "hi",
    "ipa",
    "iso",
    "jar",
    "ko",
    "lib",
    "msi",
    "msix",
    "node",
    "nupkg",
    "o",
    "obj",
    "pch",
    "pdb",
    "pkg",
    "pyc",
    "pyd",
    "pyo",
    "rlib",
    "rmeta",
    "rpm",
    "snap",
    "so",
    "swiftmodule",
    "sys",
    "war",
    "wasm",
    "whl",
    "xpi",
    "zwc",
];

/// What kind of built file this is, or `None` for one that people write.
pub fn kind(name: &str, content: &[u8]) -> Option<String> {
    if let Some((_, kind)) = STARTS.iter().find(|(start, _)| content.starts_with(start)) {
        return Some(kind.to_string());
    }
    if is_windows_program(content) {
        return Some("a Windows program or library".into());
    }
    if is_android_program(content) {
        return Some("an Android program".into());
    }
    let file = name.rsplit('/').next().unwrap_or(name).to_lowercase();
    // `libz.so.1.3` carries its version after the name.
    let numbers = file.rsplit_once(".so.").map(|(_, numbers)| numbers);
    let is_number = |byte: u8| byte.is_ascii_digit() || byte == b'.';
    let is_versioned = numbers.is_some_and(|numbers| numbers.bytes().all(is_number));
    let extension = file.rsplit_once('.').map(|(_, extension)| extension);
    let extension = extension.filter(|e| EXTENSIONS.contains(e));
    if !content.contains(&0) || !is_versioned && extension.is_none() {
        return None;
    }
    Some(format!("a built .{} file", extension.unwrap_or("so")))
}

/// `dex` on a line of its own, and its version as three digits and a zero byte. Text may start with
/// that line alone.
fn is_android_program(content: &[u8]) -> bool {
    let version = content
        .strip_prefix(b"dex\n")
        .and_then(|rest| rest.get(..4));
    version.is_some_and(|version| version[..3].iter().all(u8::is_ascii_digit) && version[3] == 0)
}

/// `MZ`, and at the place that byte 60 names, `PE`. Text may start with `MZ` alone.
fn is_windows_program(content: &[u8]) -> bool {
    let Some(place) = content.get(60..64).filter(|_| content.starts_with(b"MZ")) else {
        return false;
    };
    let place = u32::from_le_bytes(place.try_into().unwrap_or_default()) as usize;
    content
        .get(place..)
        .is_some_and(|rest| rest.starts_with(b"PE\0\0"))
}

//! What a run records about the machine and the scene file: the processor's
//! name, and the scene file's SHA-256.
//!
//! Both are best effort. A processor name that cannot be read is left empty
//! rather than guessed; a scene path that is not a readable file (such as the
//! native driver's `builtin:` scenes) gets no checksum.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::process::Command;

use sameframe_core::HostInfo;
use sha2::{Digest, Sha256};

/// [`HostInfo::current`], plus the processor's marketing name where the
/// operating system offers it.
#[must_use]
pub fn current() -> HostInfo {
    let mut host = HostInfo::current();
    host.cpu = cpu_name();
    host
}

fn cpu_name() -> Option<String> {
    let name = if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split_once(':'))
                .map(|(_, v)| v.to_owned())
        })
    } else if cfg!(target_os = "windows") {
        output(
            "reg",
            &[
                "query",
                r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "/v",
                "ProcessorNameString",
            ],
        )
        .and_then(|s| {
            s.lines()
                .find(|l| l.contains("ProcessorNameString"))
                .and_then(|l| l.split("REG_SZ").nth(1))
                .map(str::to_owned)
        })
    } else if cfg!(target_os = "macos") {
        output("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else {
        None
    };
    name.map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|n| !n.is_empty())
}

fn output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// SHA-256 of a file, as lowercase hex, or `None` if `path` is not a
/// readable regular file.
#[must_use]
pub fn file_sha256(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    sha256_of(File::open(path).ok()?).ok()
}

fn sha256_of(mut r: impl Read) -> io::Result<String> {
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_answer() {
        // FIPS 180-2, appendix B.1.
        assert_eq!(
            sha256_of(&b"abc"[..]).expect("reading a slice cannot fail"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn no_checksum_for_builtin_scenes() {
        assert_eq!(file_sha256(Path::new("builtin:cornell")), None);
    }

    #[test]
    fn cpu_name_is_tidy_when_present() {
        if let Some(n) = cpu_name() {
            assert_eq!(n, n.trim());
            assert!(!n.contains("  "));
        }
    }
}

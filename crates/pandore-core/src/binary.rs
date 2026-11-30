//! Checks on a native addon's binary before anything runs
//! (docs/specs/ADDON-ABI.md, "Native tier"). Plain byte parsing, no platform
//! API: the file is read, never executed.

use std::io::Read;
use std::path::Path;

use crate::capabilities::{Arch, Os};

/// The contract a binary speaks (`binaries[].entry`). The native SDK has the
/// same value; a test checks they match.
pub const NATIVE_ENTRY: &str = "pandore-process-1";

/// Why a binary cannot run here. Each is a `badge.reason.*` key suffix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryProblem {
    /// Missing, a directory, a link, or unreadable.
    NotAFile,
    /// Not an executable for this OS.
    WrongFormat,
    /// An executable for this OS, without code for this architecture.
    WrongArch,
}

impl BinaryProblem {
    pub fn key(self) -> &'static str {
        match self {
            BinaryProblem::NotAFile => "badge.reason.bad-binary",
            BinaryProblem::WrongFormat => "badge.reason.bad-binary",
            BinaryProblem::WrongArch => "badge.reason.binary-wrong-arch",
        }
    }
}

// Mach-O constants, from the SDK headers mach-o/loader.h and mach-o/fat.h.
const MH_MAGIC_64: u32 = 0xfeed_facf;
const FAT_MAGIC: u32 = 0xcafe_babe;
const FAT_MAGIC_64: u32 = 0xcafe_babf;
const CPU_TYPE_ARM64: u32 = 0x0100_000c;
const CPU_TYPE_X86_64: u32 = 0x0100_0007;
/// A fat header names at most this many slices here; more is not a real binary.
const MAX_FAT_SLICES: usize = 16;

/// Checks the file at `path` is a regular file that holds code for `os` and
/// `arch`. A symbolic link is refused, so the file cannot point outside the
/// package.
pub fn check(path: &Path, os: Os, arch: Arch) -> Result<(), BinaryProblem> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| BinaryProblem::NotAFile)?;
    if !meta.is_file() {
        return Err(BinaryProblem::NotAFile);
    }
    let mut head = Vec::with_capacity(8 + MAX_FAT_SLICES * 32);
    std::fs::File::open(path)
        .and_then(|f| {
            f.take((8 + MAX_FAT_SLICES * 32) as u64)
                .read_to_end(&mut head)
        })
        .map_err(|_| BinaryProblem::NotAFile)?;
    match os {
        Os::Macos => mach_o(&head, arch),
        // shortcut: ELF and PE are checked in Step 7, with their shells.
        Os::Linux | Os::Windows => Ok(()),
    }
}

fn u32_at(b: &[u8], at: usize, big_endian: bool) -> Option<u32> {
    let bytes: [u8; 4] = b.get(at..at + 4)?.try_into().ok()?;
    Some(if big_endian {
        u32::from_be_bytes(bytes)
    } else {
        u32::from_le_bytes(bytes)
    })
}

fn cpu(arch: Arch) -> u32 {
    match arch {
        Arch::Arm64 => CPU_TYPE_ARM64,
        Arch::X86_64 => CPU_TYPE_X86_64,
    }
}

fn mach_o(head: &[u8], arch: Arch) -> Result<(), BinaryProblem> {
    let want = cpu(arch);
    // Thin 64-bit Mach-O, little-endian on both supported architectures.
    if u32_at(head, 0, false) == Some(MH_MAGIC_64) {
        return match u32_at(head, 4, false) {
            Some(c) if c == want => Ok(()),
            Some(_) => Err(BinaryProblem::WrongArch),
            None => Err(BinaryProblem::WrongFormat),
        };
    }
    // Universal binary: big-endian header, then one entry per slice.
    let entry_size = match u32_at(head, 0, true) {
        Some(FAT_MAGIC) => 20,
        Some(FAT_MAGIC_64) => 32,
        _ => return Err(BinaryProblem::WrongFormat),
    };
    let count = u32_at(head, 4, true).ok_or(BinaryProblem::WrongFormat)? as usize;
    if count == 0 || count > MAX_FAT_SLICES {
        return Err(BinaryProblem::WrongFormat);
    }
    for i in 0..count {
        let c = u32_at(head, 8 + i * entry_size, true).ok_or(BinaryProblem::WrongFormat)?;
        if c == want {
            return Ok(());
        }
    }
    Err(BinaryProblem::WrongArch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = crate::test_dir(name);
        let path = dir.join("bin");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn thin(cpu: u32) -> Vec<u8> {
        let mut b = MH_MAGIC_64.to_le_bytes().to_vec();
        b.extend(cpu.to_le_bytes());
        b.extend([0; 24]);
        b
    }

    fn fat(cpus: &[u32]) -> Vec<u8> {
        let mut b = FAT_MAGIC.to_be_bytes().to_vec();
        b.extend((cpus.len() as u32).to_be_bytes());
        for c in cpus {
            b.extend(c.to_be_bytes());
            b.extend([0; 16]);
        }
        b
    }

    #[test]
    fn a_thin_binary_matches_its_architecture_only() {
        let p = file("bin-thin", &thin(CPU_TYPE_ARM64));
        assert_eq!(check(&p, Os::Macos, Arch::Arm64), Ok(()));
        assert_eq!(
            check(&p, Os::Macos, Arch::X86_64),
            Err(BinaryProblem::WrongArch)
        );
    }

    #[test]
    fn a_universal_binary_matches_each_slice() {
        let p = file("bin-fat", &fat(&[CPU_TYPE_X86_64, CPU_TYPE_ARM64]));
        assert_eq!(check(&p, Os::Macos, Arch::Arm64), Ok(()));
        assert_eq!(check(&p, Os::Macos, Arch::X86_64), Ok(()));
        let p = file("bin-fat-x86", &fat(&[CPU_TYPE_X86_64]));
        assert_eq!(
            check(&p, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::WrongArch)
        );
    }

    #[test]
    fn other_files_are_refused() {
        let p = file("bin-script", b"#!/bin/sh\necho hi\n");
        assert_eq!(
            check(&p, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::WrongFormat)
        );
        let p = file("bin-short", &[0xcf, 0xfa]);
        assert_eq!(
            check(&p, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::WrongFormat)
        );
        let p = file("bin-fat-huge", &fat(&[0; 0]));
        assert_eq!(
            check(&p, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::WrongFormat)
        );
        let dir = crate::test_dir("bin-dir");
        assert_eq!(
            check(&dir, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::NotAFile)
        );
        assert_eq!(
            check(&dir.join("missing"), Os::Macos, Arch::Arm64),
            Err(BinaryProblem::NotAFile)
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_refused() {
        let p = file("bin-target", &thin(CPU_TYPE_ARM64));
        let link = p.with_file_name("link");
        std::os::unix::fs::symlink(&p, &link).unwrap();
        assert_eq!(
            check(&link, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::NotAFile)
        );
    }
}

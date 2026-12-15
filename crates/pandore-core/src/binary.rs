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

// PE constants, from the Microsoft PE format specification.
const PE_DOS_MAGIC: u16 = 0x5a4d; // "MZ"
const PE_SIGNATURE: u32 = 0x0000_4550; // "PE\0\0"
const PE_MACHINE_AMD64: u16 = 0x8664;
const PE_MACHINE_ARM64: u16 = 0xaa64;
/// Offset of `e_lfanew` in the DOS header.
const PE_LFANEW_AT: usize = 0x3c;
/// `Characteristics` flags of the COFF header.
const PE_EXECUTABLE_IMAGE: u16 = 0x0002;
const PE_DLL: u16 = 0x2000;
/// The PE header is read when it starts within this many bytes. Linkers put it
/// at a few hundred bytes; a larger offset is refused as not a real binary.
const PE_MAX_HEADER_AT: usize = 4096;
/// How many bytes `check` reads: enough for a fat Mach-O header and for the
/// PE signature and COFF header at the largest accepted offset.
const HEAD_LEN: usize = PE_MAX_HEADER_AT + 24;

/// Checks the file at `path` is a regular file that holds code for `os` and
/// `arch`. A symbolic link is refused, so the file cannot point outside the
/// package.
pub fn check(path: &Path, os: Os, arch: Arch) -> Result<(), BinaryProblem> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| BinaryProblem::NotAFile)?;
    if !meta.is_file() {
        return Err(BinaryProblem::NotAFile);
    }
    let mut head = Vec::with_capacity(HEAD_LEN);
    std::fs::File::open(path)
        .and_then(|f| f.take(HEAD_LEN as u64).read_to_end(&mut head))
        .map_err(|_| BinaryProblem::NotAFile)?;
    match os {
        Os::Macos => mach_o(&head, arch),
        Os::Windows => pe(&head, arch),
        // shortcut: ELF is checked with the Linux shell (Step 7).
        Os::Linux => Ok(()),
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

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    let bytes: [u8; 2] = b.get(at..at + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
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

/// A PE executable: the DOS header says "MZ" and points at the PE signature,
/// then the COFF header names the machine and says whether it is an
/// executable image and not a DLL.
fn pe(head: &[u8], arch: Arch) -> Result<(), BinaryProblem> {
    if u16_at(head, 0) != Some(PE_DOS_MAGIC) {
        return Err(BinaryProblem::WrongFormat);
    }
    let at = u32_at(head, PE_LFANEW_AT, false).ok_or(BinaryProblem::WrongFormat)? as usize;
    if at > PE_MAX_HEADER_AT || u32_at(head, at, false) != Some(PE_SIGNATURE) {
        return Err(BinaryProblem::WrongFormat);
    }
    let coff = at + 4;
    let machine = u16_at(head, coff).ok_or(BinaryProblem::WrongFormat)?;
    let flags = u16_at(head, coff + 18).ok_or(BinaryProblem::WrongFormat)?;
    if flags & PE_EXECUTABLE_IMAGE == 0 || flags & PE_DLL != 0 {
        return Err(BinaryProblem::WrongFormat);
    }
    let want = match arch {
        Arch::Arm64 => PE_MACHINE_ARM64,
        Arch::X86_64 => PE_MACHINE_AMD64,
    };
    if machine == want {
        Ok(())
    } else {
        Err(BinaryProblem::WrongArch)
    }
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

    /// A minimal PE image: DOS header pointing at `at`, the signature, and a
    /// COFF header with `machine` and `flags`.
    fn pe_image(at: usize, machine: u16, flags: u16) -> Vec<u8> {
        let mut b = vec![0u8; at + 24];
        b[..2].copy_from_slice(&PE_DOS_MAGIC.to_le_bytes());
        b[PE_LFANEW_AT..PE_LFANEW_AT + 4].copy_from_slice(&(at as u32).to_le_bytes());
        b[at..at + 4].copy_from_slice(&PE_SIGNATURE.to_le_bytes());
        b[at + 4..at + 6].copy_from_slice(&machine.to_le_bytes());
        b[at + 4 + 18..at + 4 + 20].copy_from_slice(&flags.to_le_bytes());
        b
    }

    #[test]
    fn a_pe_executable_matches_its_architecture_only() {
        let p = file(
            "pe-x64",
            &pe_image(0x80, PE_MACHINE_AMD64, PE_EXECUTABLE_IMAGE),
        );
        assert_eq!(check(&p, Os::Windows, Arch::X86_64), Ok(()));
        assert_eq!(
            check(&p, Os::Windows, Arch::Arm64),
            Err(BinaryProblem::WrongArch)
        );
        let p = file(
            "pe-arm",
            &pe_image(0x100, PE_MACHINE_ARM64, PE_EXECUTABLE_IMAGE),
        );
        assert_eq!(check(&p, Os::Windows, Arch::Arm64), Ok(()));
        // An i386 image is a PE for this OS without code for either architecture.
        let p = file("pe-i386", &pe_image(0x80, 0x014c, PE_EXECUTABLE_IMAGE));
        assert_eq!(
            check(&p, Os::Windows, Arch::X86_64),
            Err(BinaryProblem::WrongArch)
        );
    }

    #[test]
    fn a_pe_header_far_in_the_file_is_read() {
        let p = file(
            "pe-far",
            &pe_image(PE_MAX_HEADER_AT, PE_MACHINE_AMD64, PE_EXECUTABLE_IMAGE),
        );
        assert_eq!(check(&p, Os::Windows, Arch::X86_64), Ok(()));
        let p = file(
            "pe-too-far",
            &pe_image(PE_MAX_HEADER_AT + 8, PE_MACHINE_AMD64, PE_EXECUTABLE_IMAGE),
        );
        assert_eq!(
            check(&p, Os::Windows, Arch::X86_64),
            Err(BinaryProblem::WrongFormat)
        );
    }

    #[test]
    fn what_is_not_a_pe_executable_is_refused_on_windows() {
        let bad = |name: &str, bytes: &[u8]| {
            let p = file(name, bytes);
            assert_eq!(
                check(&p, Os::Windows, Arch::X86_64),
                Err(BinaryProblem::WrongFormat),
                "{name}"
            );
        };
        bad("pe-script", b"#!/bin/sh\necho hi\n");
        bad("pe-short", b"MZ");
        bad("pe-macho", &thin(CPU_TYPE_X86_64));
        // A DLL is not something to run.
        bad(
            "pe-dll",
            &pe_image(0x80, PE_MACHINE_AMD64, PE_EXECUTABLE_IMAGE | PE_DLL),
        );
        // Not an executable image at all (an object file).
        bad("pe-obj", &pe_image(0x80, PE_MACHINE_AMD64, 0));
        // "MZ" but no PE signature where the DOS header points.
        let mut b = pe_image(0x80, PE_MACHINE_AMD64, PE_EXECUTABLE_IMAGE);
        b[0x80] = 0;
        bad("pe-no-signature", &b);
        // A DOS header that points past what is read.
        let mut b = pe_image(0x80, PE_MACHINE_AMD64, PE_EXECUTABLE_IMAGE);
        b[PE_LFANEW_AT..PE_LFANEW_AT + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        bad("pe-huge-offset", &b);
    }

    #[test]
    fn a_macho_is_not_a_pe_and_the_reverse() {
        let p = file(
            "pe-on-mac",
            &pe_image(0x80, PE_MACHINE_ARM64, PE_EXECUTABLE_IMAGE),
        );
        assert_eq!(
            check(&p, Os::Macos, Arch::Arm64),
            Err(BinaryProblem::WrongFormat)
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

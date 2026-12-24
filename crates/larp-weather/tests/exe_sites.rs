//! What the varied weather looks for, in a real executable of the title: every
//! script command it binds, every engine site, and the entry its hook moves.
//!
//! Runs only with `LARP_TEST_EXE` naming the title's executable (build
//! 1.0.2.1); without it the test passes and says it was skipped. The
//! executable is only read, its code never run, and it never goes into the
//! repository.
#![cfg(windows)]

use larp_weather::{game, hook};

/// The file's headers and sections at the places the loader gives them, in
/// memory of ours. `u64`s, so the image starts on a multiple of eight.
fn mapped(file: &[u8]) -> Vec<u64> {
    let u16_at = |at: usize| u16::from_le_bytes([file[at], file[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let pe = u32_at(0x3c);
    assert_eq!(&file[pe..pe + 4], b"PE\0\0", "not a PE image");
    let (sections, optional) = (u16_at(pe + 6), u16_at(pe + 20));
    let (size, headers) = (u32_at(pe + 24 + 56), u32_at(pe + 24 + 60));
    let mut image = vec![0u64; size.div_ceil(8)];
    // SAFETY: the vector's own bytes, any of which may be any value.
    let bytes = unsafe { std::slice::from_raw_parts_mut(image.as_mut_ptr().cast::<u8>(), size) };
    bytes[..headers].copy_from_slice(&file[..headers]);
    for i in 0..sections {
        let s = pe + 24 + optional + i * 40;
        let (va, raw_size, raw) = (u32_at(s + 12), u32_at(s + 16), u32_at(s + 20));
        let len = raw_size.min(size.saturating_sub(va));
        bytes[va..va + len].copy_from_slice(&file[raw..raw + len]);
    }
    image
}

#[test]
fn every_command_site_and_the_hooked_entry_are_in_the_executable() {
    let Ok(path) = std::env::var("LARP_TEST_EXE") else {
        eprintln!("skipped: LARP_TEST_EXE names no executable");
        return;
    };
    let memory = mapped(&std::fs::read(&path).expect("LARP_TEST_EXE is readable"));
    let img = game::Image::at(memory.as_ptr() as usize).expect("a PE image");
    assert_eq!(img.build, game::KNOWN_BUILD);

    let natives = game::Natives::new(game::scan_natives(&img));
    let missing: Vec<&str> = game::id::ALL.iter().filter(|(i, _)| !natives.has(*i)).map(|(_, n)| *n).collect();
    assert!(missing.is_empty(), "commands not found: {missing:?} of {} bound", natives.len());

    let wrong: Vec<&str> = game::SITES.iter().filter(|s| !game::verify(&img, s)).map(|s| s.name).collect();
    assert!(wrong.is_empty(), "sites that do not match: {wrong:?}");

    let target = natives.handler(game::id::PLAYER_PED_ID).expect("bound above");
    // SAFETY: a handler inside the copy, sixteen bytes of a function that long.
    let entry = unsafe { std::ptr::read_unaligned(target as *const [u8; 16]) };
    let (len, _, shape) = hook::moved_entry(&entry, target as u64).expect("an entry the hook moves");
    eprintln!(
        "{} commands bound; PLAYER_PED_ID at {:#x}, {len} bytes replaced ({shape}): {entry:02x?}",
        natives.len(),
        target - img.base
    );
    // push rsi; push rdi; push rbx; sub rsp, 30h, then the compare.
    assert_eq!((len, shape), (7, "prologue"));
}

//! Glass under water (`underwater_glass`), from PengVIn
//! `apps/pengvin/src/glass_scene.rs` (GPL-3.0), same game build.
//!
//! The title draws glass a second time, after its water, when the camera is
//! under water. The set-up of that pass binds the quarter-size copy of the
//! scene the title makes for it, then tests the pass type and binds its black
//! default over the copy. The glass then leaves what is behind it times one
//! minus its alpha: black where the alpha is 1. Nothing else in the title
//! samples that copy.
//!
//! The pass type's test is replaced by one that also reads the set-up's flag
//! asking for the quarter-size copy, which only this pass sets: with it set
//! the copy stays bound. The sites are `larp_game::hooks::GlassScene`.

use larp_game::hooks::GlassScene;
use larp_loader::{DetourError, patch};

/// `lea eax, [rsi-0xB]; and al, 0xDF; or al, dil`: zero, for the `je` after
/// it, when the pass type in esi is 0xB or 0x2B and the flag in dil is clear.
/// Only al is tested: the set-up's five callers pass 0xB, 0xC, 0xE and 0x2B.
pub(crate) const KEEP: [u8; 8] = [0x8D, 0x46, 0xF5, 0x24, 0xDF, 0x40, 0x08, 0xF8];

/// # Safety
/// The image at `base` is the one `hook` is for, and no title thread runs yet.
pub(crate) unsafe fn place(base: usize, hook: GlassScene) -> Result<(), DetourError> {
    // SAFETY: `patch` compares the bytes first; they are three whole
    // instructions no branch lands inside, and `KEEP` is as long, writes only
    // eax as they do and leaves the flags for the `je` after them.
    unsafe { patch(base + hook.default_test, hook.default_test_code, &KEEP) }
}

#[cfg(all(test, windows))]
mod tests {
    use super::KEEP;
    use std::ffi::c_void;

    unsafe extern "system" {
        fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        fn VirtualFree(address: *mut c_void, size: usize, kind: u32) -> i32;
    }

    /// `mov eax, esi; or eax, 0x20; cmp eax, 0x2B`.
    const TITLE: [u8; 8] = [0x89, 0xF0, 0x83, 0xC8, 0x20, 0x83, 0xF8, 0x2B];

    /// A test of the set-up, callable: the pass type goes in esi and the flag
    /// in dil, as the set-up holds them, and the answer is whether the `je`
    /// after the test would be taken.
    struct Test(*mut c_void);

    impl Test {
        fn of(test: &[u8; 8]) -> Self {
            // push rsi; push rdi; mov esi, ecx; mov edi, edx; the test; sete al; pop rdi; pop rsi; ret
            let mut code = vec![0x56, 0x57, 0x89, 0xCE, 0x89, 0xD7];
            code.extend_from_slice(test);
            code.extend_from_slice(&[0x0F, 0x94, 0xC0, 0x5F, 0x5E, 0xC3]);
            // SAFETY: a fresh private page of the process, read, written and run only here.
            unsafe {
                let page = VirtualAlloc(std::ptr::null_mut(), 4096, 0x3000, 0x40);
                assert!(!page.is_null());
                std::ptr::copy_nonoverlapping(code.as_ptr(), page.cast::<u8>(), code.len());
                Self(page)
            }
        }

        /// The pass types below 0x100 that get the defaults. The set-up's
        /// caller writes only the flag's low byte, so the rest of the register
        /// holds anything.
        fn defaulted(&self, flag: bool) -> Vec<u32> {
            // SAFETY: the page holds a whole win64 function of two integer arguments.
            let taken = unsafe { std::mem::transmute::<*mut c_void, extern "win64" fn(u32, u32) -> u8>(self.0) };
            (0..0x100).filter(|&pass| taken(pass, 0xA5A5_A500 | u32::from(flag)) != 0).collect()
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            // SAFETY: the page `of` made, no longer called.
            unsafe { VirtualFree(self.0, 0, 0x8000) };
        }
    }

    #[test]
    fn only_a_set_up_that_asks_for_the_quarter_copy_keeps_it() {
        let (title, keep) = (Test::of(&TITLE), Test::of(&KEEP));
        assert_eq!(title.defaulted(false), [0x0B, 0x2B]);
        assert_eq!(title.defaulted(true), [0x0B, 0x2B], "the title's test does not read the flag");
        assert_eq!(keep.defaulted(false), [0x0B, 0x2B], "without the flag, as the title");
        assert_eq!(keep.defaulted(true), [0u32; 0], "with the flag, the copy stays bound");
    }

    #[test]
    fn the_table_names_the_titles_test() {
        let g = larp_game::hooks::hooks("b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93")
            .and_then(|h| h.glass_scene)
            .unwrap();
        assert_eq!(g.default_test, 0x20_5046);
        assert_eq!(g.default_test_code, &TITLE);
    }
}

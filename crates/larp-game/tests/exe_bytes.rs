//! The ported hooks' bytes against a real executable of the title.
//!
//! Runs only with `LARP_TEST_EXE` naming the title's executable (the build
//! the table is for); without it the test passes and says it was skipped.
//! The executable never goes into the repository:
//!
//! ```powershell
//! $env:LARP_TEST_EXE = 'D:\path\to\game_scarlett_master.exe'
//! cargo test -p larp-game --test exe_bytes -- --nocapture
//! ```

use larp_game::hooks::{Function, hooks};

const BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// The image's sections: (virtual address, size, file offset, raw size).
struct Image {
    file: Vec<u8>,
    sections: Vec<(usize, usize, usize, usize)>,
}

impl Image {
    fn read(file: Vec<u8>) -> Self {
        let u16_at = |at: usize| u16::from_le_bytes([file[at], file[at + 1]]) as usize;
        let u32_at = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        let pe = u32_at(0x3c);
        assert_eq!(&file[pe..pe + 4], b"PE\0\0", "not a PE image");
        let count = u16_at(pe + 6);
        let optional = u16_at(pe + 20);
        let first = pe + 24 + optional;
        let sections = (0..count)
            .map(|i| {
                let s = first + i * 40;
                let (virtual_size, va, raw_size, raw) = (u32_at(s + 8), u32_at(s + 12), u32_at(s + 16), u32_at(s + 20));
                (va, virtual_size.max(raw_size), raw, raw_size)
            })
            .collect();
        Self { file, sections }
    }

    fn at(&self, rva: usize, len: usize) -> Option<&[u8]> {
        let &(va, _, raw, raw_size) = self.sections.iter().find(|&&(va, size, _, _)| (va..va + size).contains(&rva))?;
        let offset = rva - va;
        (offset + len <= raw_size).then(|| &self.file[raw + offset..raw + offset + len])
    }
}

#[test]
fn the_ported_hooks_match_the_executable() {
    let Ok(path) = std::env::var("LARP_TEST_EXE") else {
        eprintln!("skipped: LARP_TEST_EXE names no executable");
        return;
    };
    let image = Image::read(std::fs::read(&path).expect("LARP_TEST_EXE is readable"));
    let table = hooks(BUILD).expect("the table for this build");
    let mut wrong = Vec::new();
    let mut checked = 0;
    let mut check = |name: String, rva: usize, want: &[u8]| {
        checked += 1;
        if image.at(rva, want.len()) != Some(want) {
            wrong.push(format!("{name} at {rva:#x}: {:02x?}, want {want:02x?}", image.at(rva, want.len())));
        }
    };
    let function = |check: &mut dyn FnMut(String, usize, &[u8]), name: &str, f: &Function| check(name.into(), f.rva, f.entry);

    let s = table.sun_shadows.expect("sun shadows");
    for (i, site) in s.sizing.iter().enumerate() {
        check(format!("sun_shadows.sizing[{i}]"), site.rva, &site.bytes);
    }
    for (name, site) in [("levels", s.levels), ("depth", s.depth), ("fit", s.fit), ("publish", s.publish)] {
        check(format!("sun_shadows.{name}"), site.rva, &site.bytes);
    }

    let t = table.tree_lod.expect("tree LOD");
    function(&mut check, "tree_lod.bounds", &t.bounds);
    for (name, site) in [
        ("classify", t.classify),
        ("approach", t.approach),
        ("activation", t.activation),
        ("model", t.model),
        ("refresh", t.refresh),
        ("instance", t.instance),
        ("batches", t.batches),
        ("mesh", t.mesh),
        ("fade", t.fade),
        ("selection", t.selection),
        ("coverage", t.coverage),
    ] {
        check(format!("tree_lod.{name}"), site.rva, &site.bytes);
    }

    let g = table.glass_scene.expect("glass scene");
    check("glass_scene.default_test".into(), g.default_test, g.default_test_code);

    let n = table.native_jobs.expect("native jobs");
    for (name, f) in [
        ("index_lookup", n.index_lookup),
        ("sphere_select", n.sphere_select),
        ("recycle_buckets", n.recycle_buckets),
        ("release_dependencies", n.release_dependencies),
    ] {
        function(&mut check, &format!("native_jobs.{name}"), &f);
    }

    eprintln!("checked {checked} sites against {path}");
    assert!(wrong.is_empty(), "sites that differ:\n{}", wrong.join("\n"));
}

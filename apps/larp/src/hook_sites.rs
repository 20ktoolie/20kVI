//! Every hook the runner places, on a mapped copy of the real executable:
//! which bytes of the title's code each one writes, and that no two write
//! the same ones. No title code runs.
//!
//! Needs the title's executable (build 1.0.2.1), and a process of its own
//! (the hooks' state is the process's), so it runs only when asked for:
//!
//! ```powershell
//! $env:LARP_TEST_EXE = 'D:\path\to\game_scarlett_master.exe'
//! cargo test -p larp --bin vodka hook_sites -- --ignored --nocapture
//! ```
//!
//! With `LARP_TEST_PARTS=off` the parts from larp-more-better are off, and it
//! checks that they write nothing. The mapped copy stays in the temporary
//! folder's `larp-hook-sites` for the next run.
//!
//! The order is `run`'s. Left out: what needs a graphics device (the
//! upscalers), the import hooks, which write no code, and the prompts.

use std::collections::BTreeMap;
use std::ops::Range;

/// The parts from larp-more-better that change code, and at how many sites.
/// (`shadow_bias_fix` changes none: it reads the pipelines' descriptions.)
const PARTS: [(&str, usize); 5] =
    [("crash guards", 9), ("join wake", 3), ("weather", 1), ("water order", 16), ("spin fixes", 3)];

/// The title's executable sections, and what they held after the last look.
struct Code {
    base: usize,
    sections: Vec<(usize, Vec<u8>)>,
    /// Every byte written so far, by its place in the image: who wrote it.
    owner: BTreeMap<usize, &'static str>,
    /// What each hook wrote, bytes a few apart taken as one site.
    sites: Vec<(&'static str, Vec<Range<usize>>)>,
    shared: Vec<String>,
}

impl Code {
    const CHUNK: usize = 4096;

    fn new(base: usize, sections: impl Iterator<Item = (usize, usize)>) -> Self {
        let sections = sections.map(|(rva, len)| (rva, live(base + rva, len).to_vec())).collect();
        Self { base, sections, owner: BTreeMap::new(), sites: Vec::new(), shared: Vec::new() }
    }

    /// Runs `place`, then notes the code bytes that changed as `name`'s.
    fn after(&mut self, name: &'static str, place: impl FnOnce()) {
        place();
        let mut written = Vec::new();
        for (rva, was) in &mut self.sections {
            let now = live(self.base + *rva, was.len());
            for (i, (now, was)) in now.chunks(Self::CHUNK).zip(was.chunks_mut(Self::CHUNK)).enumerate() {
                if now != was {
                    let at = *rva + i * Self::CHUNK;
                    written.extend((0..now.len()).filter(|&b| now[b] != was[b]).map(|b| at + b));
                    was.copy_from_slice(now);
                }
            }
        }
        let mut sites: Vec<Range<usize>> = Vec::new();
        for at in written {
            if let Some(first) = self.owner.insert(at, name) {
                self.shared.push(format!("title+{at:#x}: {first}, then {name}"));
            }
            match sites.last_mut() {
                Some(site) if at < site.end + 4 => site.end = at + 1,
                _ => sites.push(at..at + 1),
            }
        }
        self.sites.push((name, sites));
    }

    fn of(&self, name: &str) -> &[Range<usize>] {
        &self.sites.iter().find(|(n, _)| *n == name).expect(name).1
    }
}

/// `len` bytes of mapped code at `at`, as they are now.
fn live(at: usize, len: usize) -> &'static [u8] {
    // SAFETY: a section of the image the test mapped and keeps; nothing
    // writes to it while the slice is read (one thread places the hooks).
    unsafe { std::slice::from_raw_parts(at as *const u8, len) }
}

#[test]
#[ignore = "needs LARP_TEST_EXE and a process of its own"]
fn every_hook_writes_bytes_of_its_own() {
    let exe = std::env::var("LARP_TEST_EXE").expect("LARP_TEST_EXE names the title's executable");
    larp_core::logging::init();
    let on = if std::env::var("LARP_TEST_PARTS").is_ok_and(|v| v == "off") { "off" } else { "on" };
    let dir = std::env::temp_dir().join("larp-hook-sites");
    std::fs::create_dir_all(&dir).unwrap();
    // Every option that changes code, on; the parts as asked for.
    let ini = dir.join("settings.ini");
    std::fs::write(
        &ini,
        format!(
            "[test]\ncrash_guards = {on}\njoin_wake = {on}\nspin_fixes = {on}\nshadow_bias_fix = {on}\n\
             water_order = {on}\nvaried_weather = {on}\nunderwater_glass = on\nfast_cpu_jobs = on\n\
             sun_shadows = high\ntree_lod_distance = 2\n"
        ),
    )
    .unwrap();

    let prepared = larp_loader::prepare(&std::fs::read(exe).expect("LARP_TEST_EXE is readable")).unwrap();
    let hash = prepared.original_hash.to_hex();
    let image = larp_loader::load(&prepared, &dir).unwrap();
    let (base, size) = (image.base(), image.info().size_of_image as usize);
    larp_hle::runtime::set_main_image(base);
    larp_hle::settings::load(ini);

    let code_sections = image.info().sections.iter().filter(|s| s.characteristics & 0x2000_0000 != 0);
    let mut code = Code::new(base, code_sections.map(|s| (s.rva as usize, s.virtual_size as usize)));
    use crate::hooks;
    code.after("parachute guard", || assert!(larp_loader::enable_parachute_guard(&hash, base)));
    code.after("dualsense", larp_hle::modules::gameinput::install_dualsense_triggers);
    code.after("recording threads", || crate::subrender::recording_threads(&hash, base));
    code.after("bvh memory", || assert!(hooks::bvh_memory(&hash, base)));
    code.after("constant uploads", || hooks::constant_uploads(&hash, base));
    code.after("fence wait", || hooks::fence_wait(&hash, base));
    code.after("spatial audio", || hooks::spatial_audio_init(&hash, base));
    // SAFETY: the image for this hash, mapped at `base`; no title code runs.
    code.after("audio mix unlock", || unsafe { hooks::audio_mix_unlock(&hash, base) });
    code.after("capacities", || hooks::capacities(&hash, base));
    // SAFETY: as above.
    code.after("range allocator", || unsafe { hooks::range_allocator(&hash, base) });
    code.after("crash guards", || hooks::crash_guards(&hash, base, size));
    code.after("pieces", || crate::pieces::install(&hash, base).unwrap());
    code.after("stream pager", || hooks::stream_pager(&hash, base, None).unwrap());
    code.after("mips", || crate::mips::install(&hash, base).unwrap());
    code.after("streamed final", || hooks::streamed_final(&hash, base));
    code.after("mouselook", || larp_hle::mouselook::install_for(&hash, base));
    code.after("vehicle", || larp_hle::vehicle::install_for(&hash, base));
    code.after("native actions", || larp_hle::native_actions::install_for(&hash, base));
    // SAFETY: as above.
    code.after("join wake", || unsafe { larp_hle::joinwake::install(&hash, base, size) });
    code.after("render phases", || hooks::render_phases(&hash, base));
    code.after("render phases create", || hooks::render_phases_create(&hash, base));
    code.after("reflex", || hooks::reflex(&hash, base));
    code.after("global tables", || hooks::global_tables(&hash, base));
    code.after("descriptor tables", || hooks::descriptor_tables(&hash, base));
    code.after("wcheap final", || hooks::wcheap_final(&hash, base));
    code.after("view pool free", || hooks::view_pool_free(&hash, base));
    code.after("stream band", || hooks::stream_band_choice(&hash, base));
    code.after("settings", || hooks::settings(&hash, base));
    code.after("sun shadows", || hooks::sun_shadows(&hash, base));
    code.after("tree lod", || hooks::tree_lod(&hash, base));
    code.after("fast cpu jobs", || hooks::fast_cpu_jobs(&hash, base));
    code.after("underwater glass", || hooks::underwater_glass(&hash, base));
    code.after("first person", || hooks::first_person(&hash, base));
    code.after("turn limit", || hooks::turn_limit(&hash, base));
    code.after("population", || hooks::population(&hash, base));
    code.after("aim vignette", || hooks::aim_vignette(&hash, base));
    code.after("rain height", || hooks::rain_height_range(&hash, base));
    code.after("instance list guard", || hooks::install_instance_list_guard(&hash, base, size));
    code.after("record room", || crate::record_room::install(&hash, base));
    code.after("weather", || crate::weather::install(&hash, base));
    let fixes = crate::weather::installed();
    code.after("rain", || crate::rain::install(&hash, base, size, fixes));
    // SAFETY: as above.
    code.after("water order", || unsafe { larp_hle::water_order::install(&hash, base, size) });
    code.after("copyback", || crate::copyback::install(&hash, base).unwrap());
    code.after("mip counts", || hooks::mip_counts(&hash, base));
    code.after("video planes", || hooks::video_planes(&hash, base));
    code.after("heap events", || crate::heap_events::heap_events(&hash, base));
    code.after("spin fixes", || crate::spinfix::install(&hash, base));
    larp_core::logging::flush();

    for (name, sites) in &code.sites {
        let text: Vec<String> = sites.iter().map(|s| format!("{:#x}+{}", s.start, s.len())).collect();
        eprintln!("{name:22} {:3} {}", sites.len(), text.join(" "));
    }
    assert!(!fixes, "the season fixes stay out while the varied weather is on");
    assert!(code.shared.is_empty(), "bytes two hooks write:\n{}", code.shared.join("\n"));
    for (part, sites) in PARTS {
        assert_eq!(code.of(part).len(), if on == "on" { sites } else { 0 }, "{part}");
    }
    assert_eq!(code.of("rain").len(), 1);
}

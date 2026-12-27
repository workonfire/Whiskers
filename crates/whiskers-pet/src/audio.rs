use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use whiskers_assets::{SoundsManifest, VoiceProfile, default_sound_search_dirs};
use whiskers_core::{SoundEvent, SoundId};

const IDLE_STREAM_TIMEOUT: Duration = Duration::from_secs(3);
const RETRY_AUDIO_INIT_COOLDOWN: Duration = Duration::from_secs(30);
const MAX_NUMBERED_VARIANTS: usize = 8;

/// Asset-driven sound engine backed by `rodio` with lazy on-demand stream creation.
///
/// Plays `.wav` / `.ogg` audio files declared in `[sounds]` of `character.toml`
/// (including exact paths, lists, and `*` wildcards) or discovered from per-skin,
/// per-character, user, and bundled `assets/sounds/` directories (`_1.._8` variants).
pub struct AudioEngine {
    stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    active_sinks: Vec<Sink>,
    last_activity: Option<Instant>,
    last_init_failure: Option<Instant>,
    last_variant: HashMap<String, usize>,
    rng_state: u64,
    voice_profile: VoiceProfile,
    sounds_manifest: SoundsManifest,
    character_roots: Vec<PathBuf>,
    character_sound_dirs: Vec<PathBuf>,
    global_sound_dirs: Vec<PathBuf>,
    volume: f32,
    muted: bool,
    headless: bool,
}

impl AudioEngine {
    pub fn new(
        volume: f32,
        muted: bool,
        headless: bool,
        voice_profile: VoiceProfile,
        sounds_manifest: SoundsManifest,
        character_roots: Vec<PathBuf>,
        character_sound_dirs: Vec<PathBuf>,
    ) -> Self {
        Self {
            stream: None,
            handle: None,
            active_sinks: Vec::new(),
            last_activity: None,
            last_init_failure: None,
            last_variant: HashMap::new(),
            rng_state: 0xA0D1_0E42_C0DE_5EED,
            voice_profile,
            sounds_manifest,
            character_roots,
            character_sound_dirs,
            global_sound_dirs: default_sound_search_dirs(),
            volume: volume.clamp(0.0, 1.0),
            muted,
            headless,
        }
    }

    pub fn set_character_audio(
        &mut self,
        voice_profile: VoiceProfile,
        sounds_manifest: SoundsManifest,
        character_roots: Vec<PathBuf>,
        sound_dirs: Vec<PathBuf>,
    ) {
        if self.voice_profile != voice_profile || self.sounds_manifest != sounds_manifest {
            self.last_variant.clear();
        }
        self.voice_profile = voice_profile;
        self.sounds_manifest = sounds_manifest;
        self.character_roots = character_roots;
        self.character_sound_dirs = sound_dirs;
    }

    pub fn set_volume(&mut self, volume: f32, muted: bool) {
        self.volume = volume.clamp(0.0, 1.0);
        self.muted = muted;
        if self.muted || self.volume <= 0.005 {
            self.release_stream();
        }
    }

    /// Drops the active `OutputStream` once all playing sounds have finished and the idle
    /// grace period has elapsed, allowing PipeWire/PulseAudio and audio hardware to sleep.
    pub fn release_if_idle(&mut self) {
        if self.stream.is_none() {
            return;
        }
        self.active_sinks.retain(|sink| !sink.empty());
        if !self.active_sinks.is_empty() {
            self.last_activity = Some(Instant::now());
            return;
        }
        let idle_long_enough = self
            .last_activity
            .map(|t| t.elapsed() >= IDLE_STREAM_TIMEOUT)
            .unwrap_or(true);
        if idle_long_enough {
            self.release_stream();
        }
    }

    fn release_stream(&mut self) {
        self.active_sinks.clear();
        self.handle = None;
        self.stream = None;
        self.last_activity = None;
    }

    fn ensure_stream(&mut self) -> Option<&OutputStreamHandle> {
        if self.headless {
            return None;
        }
        if self.handle.is_none() {
            if let Some(failed_at) = self.last_init_failure
                && failed_at.elapsed() < RETRY_AUDIO_INIT_COOLDOWN
            {
                return None;
            }
            match OutputStream::try_default() {
                Ok((stream, handle)) => {
                    tracing::debug!("Audio output stream opened on demand via rodio");
                    self.stream = Some(stream);
                    self.handle = Some(handle);
                    self.last_init_failure = None;
                }
                Err(err) => {
                    tracing::warn!("Audio output unavailable ({err}); continuing muted");
                    self.last_init_failure = Some(Instant::now());
                    return None;
                }
            }
        }
        self.handle.as_ref()
    }

    fn next_rand(&mut self) -> u64 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Picks a variant index in `0..count` while avoiding immediate repeats when `count > 1`.
    fn pick_variant_index(&mut self, sound_key: &str, count: usize) -> usize {
        if count <= 1 {
            self.last_variant.insert(sound_key.to_string(), 0);
            return 0;
        }
        let chosen = match self.last_variant.get(sound_key).copied() {
            Some(prev) if prev < count => {
                let offset = 1 + (self.next_rand() as usize % (count - 1));
                (prev + offset) % count
            }
            _ => self.next_rand() as usize % count,
        };
        self.last_variant.insert(sound_key.to_string(), chosen);
        chosen
    }

    pub fn play_sound_id(&mut self, sound_id: &SoundId) {
        if self.headless || self.muted || self.volume <= 0.005 {
            return;
        }
        let paths = find_sound_assets_for_id(
            sound_id,
            self.voice_profile,
            &self.sounds_manifest,
            &self.character_roots,
            &self.character_sound_dirs,
            &self.global_sound_dirs,
        );
        if paths.is_empty() {
            return;
        }

        let pick = self.pick_variant_index(sound_id.as_str(), paths.len());
        let chosen_path = &paths[pick];

        let Ok(file) = File::open(chosen_path) else {
            tracing::warn!("Failed to open sound asset {}", chosen_path.display());
            return;
        };
        let Ok(source) = Decoder::new(BufReader::new(file)) else {
            tracing::warn!("Failed to decode sound asset {}", chosen_path.display());
            return;
        };

        let Some(handle) = self.ensure_stream() else {
            return;
        };
        let Ok(sink) = Sink::try_new(handle) else {
            return;
        };
        sink.set_volume(self.volume * 0.48);
        self.active_sinks.retain(|s| !s.empty());
        sink.append(source);
        self.active_sinks.push(sink);
        self.last_activity = Some(Instant::now());
    }

    #[allow(dead_code)]
    pub fn play(&mut self, event: SoundEvent) {
        self.play_sound_id(&event.to_sound_id());
    }
}

fn sound_event_stems(event: SoundEvent) -> &'static [&'static str] {
    match event {
        SoundEvent::Happy => &["purr", "happy"],
        SoundEvent::Vocal => &["meow", "vocal"],
        SoundEvent::Chirp => &["chirp", "trill", "prrt", "meow", "vocal"],
        SoundEvent::Yawn => &["yawn", "stretch"],
        SoundEvent::SleepPurr => &["sleep_purr", "sleep", "snore", "purr", "happy"],
        SoundEvent::SadMeow => &["sad_meow", "sad", "hungry", "whine", "meow", "vocal"],
        SoundEvent::Surprised => &["surprised", "squeak", "meow", "vocal"],
        SoundEvent::Munch => &["munch", "eat"],
        SoundEvent::Slurp => &["slurp", "drink", "munch"],
        SoundEvent::Splash => &["splash", "bath"],
        SoundEvent::Bounce => &["bounce", "boing"],
        SoundEvent::Coin => &["coin", "chime", "bell"],
        SoundEvent::PomodoroBell => &["bell", "pomodoro"],
    }
}

fn collect_stem_files(dir: &Path, stem: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for ext in ["wav", "ogg"] {
        let exact = dir.join(format!("{stem}.{ext}"));
        if exact.is_file() {
            found.push(exact);
        }
        for n in 1..=MAX_NUMBERED_VARIANTS {
            let numbered = dir.join(format!("{stem}_{n}.{ext}"));
            if numbered.is_file() {
                found.push(numbered);
            }
        }
    }
    found
}

fn search_dir_for_stems(dir: &Path, stems: &[&str]) -> Vec<PathBuf> {
    if !dir.is_dir() {
        return Vec::new();
    }
    for stem in stems {
        let matches = collect_stem_files(dir, stem);
        if !matches.is_empty() {
            return matches;
        }
    }
    Vec::new()
}

/// Expands a relative file path or simple filename wildcard (e.g. `"sounds/keys_*.wav"`)
/// relative to `root`.
fn resolve_manifest_pattern(root: &Path, pattern: &str) -> Vec<PathBuf> {
    let rel = Path::new(pattern);
    if !pattern.contains('*') {
        let full = root.join(rel);
        return if full.is_file() {
            vec![full]
        } else {
            Vec::new()
        };
    }

    let Some(file_pat) = rel.file_name().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    let Some((prefix, suffix)) = file_pat.split_once('*') else {
        return Vec::new();
    };
    let dir = match rel.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => root.join(parent),
        _ => root.to_path_buf(),
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut matched = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.len() >= prefix.len() + suffix.len()
            && name.starts_with(prefix)
            && name.ends_with(suffix)
        {
            matched.push(path);
        }
    }
    matched.sort();
    matched
}

/// Resolves audio asset files for any declarative `SoundId`.
///
/// Search priority:
/// 1. Explicit `[sounds]` manifest entry in `character.toml` (skin root first, then character root).
/// 2. Per-skin and per-character `sounds/` directories (exact `sound_id` stem first, then built-in stems).
/// 3. For built-in events, `<global_dir>/<voice_profile>/` (if vocal and not `Silent`) then `<global_dir>/`.
pub(crate) fn find_sound_assets_for_id(
    sound_id: &SoundId,
    voice_profile: VoiceProfile,
    sounds_manifest: &SoundsManifest,
    character_roots: &[PathBuf],
    character_sound_dirs: &[PathBuf],
    global_sound_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    // 1. Explicit `[sounds]` entry in `character.toml`.
    if let Some(spec) = sounds_manifest.entries.get(sound_id.as_str()) {
        for root in character_roots {
            let mut found = Vec::new();
            for pat in spec.patterns() {
                found.extend(resolve_manifest_pattern(root, pat));
            }
            if !found.is_empty() {
                return found;
            }
        }
    }

    let builtin = SoundEvent::from_sound_id(sound_id);

    // 2. Convention `sounds/` directories inside skin/character pack.
    for dir in character_sound_dirs {
        let direct = collect_stem_files(dir, sound_id.as_str());
        if !direct.is_empty() {
            return direct;
        }
        if let Some(ev) = builtin {
            let matches = search_dir_for_stems(dir, sound_event_stems(ev));
            if !matches.is_empty() {
                return matches;
            }
        }
    }

    // 3. Global bundled/user `assets/sounds/` directories for built-in events.
    if let Some(ev) = builtin {
        let stems = sound_event_stems(ev);
        if ev.is_vocal() {
            let Some(profile_dir) = voice_profile.dir_name() else {
                return Vec::new();
            };
            for global_dir in global_sound_dirs {
                let matches = search_dir_for_stems(&global_dir.join(profile_dir), stems);
                if !matches.is_empty() {
                    return matches;
                }
                let matches = search_dir_for_stems(global_dir, stems);
                if !matches.is_empty() {
                    return matches;
                }
            }
        } else {
            for global_dir in global_sound_dirs {
                let matches = search_dir_for_stems(global_dir, stems);
                if !matches.is_empty() {
                    return matches;
                }
            }
        }
    }

    Vec::new()
}

#[cfg(test)]
pub(crate) fn find_sound_assets(
    event: SoundEvent,
    voice_profile: VoiceProfile,
    character_sound_dirs: &[PathBuf],
    global_sound_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    find_sound_assets_for_id(
        &event.to_sound_id(),
        voice_profile,
        &SoundsManifest::default(),
        &[],
        character_sound_dirs,
        global_sound_dirs,
    )
}

#[cfg(test)]
mod tests;

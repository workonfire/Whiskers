use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use whiskers_assets::{SoundsManifest, VoiceProfile, default_sound_search_dirs};
use whiskers_core::SoundId;

const IDLE_STREAM_TIMEOUT: Duration = Duration::from_secs(3);
const RETRY_AUDIO_INIT_COOLDOWN: Duration = Duration::from_secs(30);
const MAX_NUMBERED_VARIANTS: usize = 8;

/// Asset-driven sound engine backed by `rodio` with lazy on-demand stream creation.
///
/// Plays `.wav` / `.ogg` audio files declared in `[sounds]` of `character.toml`
/// (including exact paths, lists, and `*` wildcards) or resolved from global
/// `assets/sounds/` directories for built-in `SoundId`s (`_1.._8` variants).
pub struct AudioEngine {
    sink: Option<MixerDeviceSink>,
    active_players: Vec<Player>,
    last_activity: Option<Instant>,
    last_init_failure: Option<Instant>,
    last_variant: HashMap<String, usize>,
    rng_state: u64,
    voice_profile: VoiceProfile,
    sounds_manifest: SoundsManifest,
    character_roots: Vec<PathBuf>,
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
    ) -> Self {
        Self {
            sink: None,
            active_players: Vec::new(),
            last_activity: None,
            last_init_failure: None,
            last_variant: HashMap::new(),
            rng_state: 0xA0D1_0E42_C0DE_5EED,
            voice_profile,
            sounds_manifest,
            character_roots,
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
    ) {
        if self.voice_profile != voice_profile || self.sounds_manifest != sounds_manifest {
            self.last_variant.clear();
        }
        self.voice_profile = voice_profile;
        self.sounds_manifest = sounds_manifest;
        self.character_roots = character_roots;
    }

    pub fn set_volume(&mut self, volume: f32, muted: bool) {
        self.volume = volume.clamp(0.0, 1.0);
        self.muted = muted;
        if self.muted || self.volume <= 0.005 {
            self.release_stream();
        }
    }

    /// Drops the active `MixerDeviceSink` once all playing sounds have finished and the idle
    /// grace period has elapsed, allowing PipeWire/PulseAudio and audio hardware to sleep
    /// and ensuring subsequent playback follows default output device changes (e.g. Bluetooth).
    pub fn release_if_idle(&mut self) {
        if self.sink.is_none() {
            return;
        }
        self.active_players.retain(|player| !player.empty());
        if !self.active_players.is_empty() {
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
        self.active_players.clear();
        self.sink = None;
        self.last_activity = None;
    }

    fn ensure_sink(&mut self) -> Option<&MixerDeviceSink> {
        if self.headless {
            return None;
        }
        if self.sink.is_none() {
            if let Some(failed_at) = self.last_init_failure
                && failed_at.elapsed() < RETRY_AUDIO_INIT_COOLDOWN
            {
                return None;
            }
            match open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    self.sink = Some(sink);
                    self.last_init_failure = None;
                }
                Err(err) => {
                    tracing::warn!("Audio output unavailable ({err}); continuing muted");
                    self.last_init_failure = Some(Instant::now());
                    return None;
                }
            }
        }
        self.sink.as_ref()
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
        let Ok(source) = Decoder::try_from(file) else {
            tracing::warn!("Failed to decode sound asset {}", chosen_path.display());
            return;
        };

        let Some(sink) = self.ensure_sink() else {
            return;
        };
        let player = Player::connect_new(sink.mixer());
        player.set_volume(self.volume * 0.48);
        player.append(source);
        self.active_players.retain(|p| !p.empty());
        self.active_players.push(player);
        self.last_activity = Some(Instant::now());
    }
}

/// Opens the default audio output sink.
///
/// On PipeWire/ALSA, `BufferSize::Default` lets the sound server schedule at its native graph
/// quantum (~21 ms on speakers, adapting cleanly to Bluetooth A2DP without underruns).
/// On legacy PulseAudio fallback, `rodio`'s fixed buffer is kept because PulseAudio's
/// `BufferSize::Default` (`tlength = -1`) defaults to a ~2 s prebuffer.
#[cfg(target_os = "linux")]
fn open_default_sink() -> Result<MixerDeviceSink, rodio::stream::DeviceSinkError> {
    use cpal::traits::HostTrait as _;

    let host = cpal::default_host();
    let host_id = host.id();
    let use_default_buffer = !matches!(host_id, cpal::HostId::PulseAudio);

    let sink = host
        .default_output_device()
        .ok_or(rodio::stream::DeviceSinkError::NoDevice)
        .and_then(|device| {
            let mut builder = DeviceSinkBuilder::from_device(device)?;
            if use_default_buffer {
                builder = builder.with_buffer_size(rodio::cpal::BufferSize::Default);
            }
            builder.open_sink_or_fallback()
        })
        .or_else(|_| DeviceSinkBuilder::open_default_sink())?;

    tracing::debug!(
        host = %host_id,
        config = ?sink.config(),
        "Audio output sink opened on demand via rodio"
    );
    Ok(sink)
}

#[cfg(not(target_os = "linux"))]
fn open_default_sink() -> Result<MixerDeviceSink, rodio::stream::DeviceSinkError> {
    let sink = DeviceSinkBuilder::open_default_sink()?;
    tracing::debug!(
        config = ?sink.config(),
        "Audio output sink opened on demand via rodio"
    );
    Ok(sink)
}

fn collect_stem_files(dir: &Path, stem: &str) -> Vec<PathBuf> {
    if !dir.is_dir() {
        return Vec::new();
    }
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
/// 2. For built-in `SoundId`s, `<global_dir>/<voice_profile>/` (if vocal and not `Silent`)
///    or `<global_dir>/` (for shared non-vocal SFX), matching canonical `sound_id` stems 1:1.
pub(crate) fn find_sound_assets_for_id(
    sound_id: &SoundId,
    voice_profile: VoiceProfile,
    sounds_manifest: &SoundsManifest,
    character_roots: &[PathBuf],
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

    // 2. Global bundled/user `assets/sounds/` directories for built-in SoundIds (canonical 1:1 stem).
    if sound_id.is_builtin() {
        let stem = sound_id.as_str();
        if sound_id.is_vocal() {
            let Some(profile_dir) = voice_profile.dir_name() else {
                return Vec::new();
            };
            for global_dir in global_sound_dirs {
                let matches = collect_stem_files(&global_dir.join(profile_dir), stem);
                if !matches.is_empty() {
                    return matches;
                }
            }
        } else {
            for global_dir in global_sound_dirs {
                let matches = collect_stem_files(global_dir, stem);
                if !matches.is_empty() {
                    return matches;
                }
            }
        }
    }

    Vec::new()
}

#[cfg(test)]
mod tests;

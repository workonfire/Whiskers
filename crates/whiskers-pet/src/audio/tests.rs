use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use rodio::{Decoder, Source};

use super::*;

fn repo_sounds_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds")
}

#[test]
fn bundled_wav_assets_exist_and_decode_for_all_events_and_profiles() {
    let global_dirs = vec![repo_sounds_dir()];

    for profile in [
        VoiceProfile::Cat,
        VoiceProfile::Cute,
        VoiceProfile::Dog,
        VoiceProfile::Bird,
        VoiceProfile::Silent,
    ] {
        for ev in SoundEvent::ALL {
            let paths = find_sound_assets(ev, profile, &[], &global_dirs);
            if profile == VoiceProfile::Silent && ev.is_vocal() {
                assert!(
                    paths.is_empty(),
                    "Silent profile should not resolve global vocal assets for {ev:?}"
                );
                continue;
            }
            assert!(
                !paths.is_empty(),
                "missing bundled audio asset for ({ev:?}, {profile:?})"
            );
            for path in paths {
                let file = File::open(&path)
                    .unwrap_or_else(|e| panic!("failed to open {}: {e}", path.display()));
                let decoder = Decoder::new(BufReader::new(file))
                    .unwrap_or_else(|e| panic!("failed to decode {}: {e}", path.display()));
                assert!(decoder.sample_rate() >= 16_000);
                let sample_count = decoder.take(256).count();
                assert!(
                    sample_count > 0,
                    "decoded zero samples from {}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn variant_picker_avoids_immediate_repeats() {
    let mut engine = AudioEngine::new(
        0.8,
        false,
        true,
        VoiceProfile::Cat,
        SoundsManifest::default(),
        Vec::new(),
        Vec::new(),
    );
    let mut prev = engine.pick_variant_index(SoundId::VOCAL, 4);
    for _ in 0..24 {
        let next = engine.pick_variant_index(SoundId::VOCAL, 4);
        assert!(next < 4);
        assert_ne!(
            next, prev,
            "picker should not repeat the exact same variant back-to-back"
        );
        prev = next;
    }
}

#[test]
fn character_sound_overrides_support_numbered_variants_and_fallbacks() {
    let base = std::env::temp_dir().join(format!(
        "whiskers_audio_asset_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();

    std::fs::write(base.join("meow.ogg"), b"fake").unwrap();
    std::fs::write(base.join("meow_1.ogg"), b"fake").unwrap();
    std::fs::write(base.join("meow_2.wav"), b"fake").unwrap();
    std::fs::write(base.join("purr_1.wav"), b"fake").unwrap();

    let char_dirs = vec![base.clone()];
    let global_dirs = vec![repo_sounds_dir()];

    // Character directory overrides global assets/sounds/cat/.
    let vocal = find_sound_assets(SoundEvent::Vocal, VoiceProfile::Cat, &char_dirs, &global_dirs);
    assert_eq!(vocal.len(), 3);
    assert!(vocal.iter().all(|p| p.starts_with(&base)));

    // SadMeow falls back to character's custom `meow` files before global defaults.
    let sad = find_sound_assets(SoundEvent::SadMeow, VoiceProfile::Cat, &char_dirs, &global_dirs);
    assert_eq!(sad.len(), 3);
    assert!(sad.iter().all(|p| p.starts_with(&base)));

    // Happy picks up numbered `purr_1.wav` from character directory.
    let purr = find_sound_assets(SoundEvent::Happy, VoiceProfile::Cat, &char_dirs, &global_dirs);
    assert_eq!(purr, vec![base.join("purr_1.wav")]);

    // Even under VoiceProfile::Silent, an explicit character override still resolves.
    let silent_override =
        find_sound_assets(SoundEvent::Happy, VoiceProfile::Silent, &char_dirs, &global_dirs);
    assert_eq!(silent_override, vec![base.join("purr_1.wav")]);

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn lazy_audio_engine_starts_without_open_stream() {
    let mut engine = AudioEngine::new(
        0.8,
        false,
        true,
        VoiceProfile::Cat,
        SoundsManifest::default(),
        Vec::new(),
        Vec::new(),
    );
    assert!(engine.stream.is_none());
    assert!(engine.handle.is_none());
    engine.play(SoundEvent::Vocal);
    engine.play(SoundEvent::Happy);
    engine.play(SoundEvent::Chirp);
    assert!(engine.stream.is_none());
    engine.release_if_idle();
    assert!(engine.stream.is_none());
}

#[test]
fn declarative_sounds_manifest_supports_custom_ids_lists_and_wildcards() {
    use whiskers_assets::SoundSourceSpec;

    let base = std::env::temp_dir().join(format!(
        "whiskers_audio_manifest_test_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let char_sounds = base.join("sounds");
    let skin_root = base.join("skins/dark");
    let skin_sounds = skin_root.join("sounds");
    std::fs::create_dir_all(&char_sounds).unwrap();
    std::fs::create_dir_all(&skin_sounds).unwrap();

    std::fs::write(char_sounds.join("pacman_1.wav"), b"fake").unwrap();
    std::fs::write(char_sounds.join("pacman_2.wav"), b"fake").unwrap();
    std::fs::write(char_sounds.join("keys_a.wav"), b"fake").unwrap();
    std::fs::write(char_sounds.join("keys_b.wav"), b"fake").unwrap();
    std::fs::write(char_sounds.join("convention_sfx_1.ogg"), b"fake").unwrap();
    std::fs::write(skin_sounds.join("pacman_1.wav"), b"skin-override").unwrap();

    let mut manifest = SoundsManifest::default();
    manifest.fallback_voice_profile = Some(VoiceProfile::Cute);
    manifest.entries.insert(
        "pacman_sync".into(),
        SoundSourceSpec::Multiple(vec![
            "sounds/pacman_1.wav".into(),
            "sounds/pacman_2.wav".into(),
        ]),
    );
    manifest.entries.insert(
        "typing_soft".into(),
        SoundSourceSpec::Single("sounds/keys_*.wav".into()),
    );

    let roots = vec![skin_root.clone(), base.clone()];
    let sound_dirs = vec![skin_sounds.clone(), char_sounds.clone()];
    let global_dirs = vec![repo_sounds_dir()];

    // Skin root takes priority when resolving manifest entry.
    let sync = find_sound_assets_for_id(
        &SoundId::from("pacman_sync"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &sound_dirs,
        &global_dirs,
    );
    assert_eq!(sync, vec![skin_sounds.join("pacman_1.wav")]);

    // Wildcard pattern expands deterministically from character root.
    let typing = find_sound_assets_for_id(
        &SoundId::from("typing_soft"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &sound_dirs,
        &global_dirs,
    );
    assert_eq!(
        typing,
        vec![char_sounds.join("keys_a.wav"), char_sounds.join("keys_b.wav")]
    );

    // Custom SoundId without explicit [sounds] entry resolves via sounds/<id>_1.ogg convention.
    let conv = find_sound_assets_for_id(
        &SoundId::from("convention_sfx"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &sound_dirs,
        &global_dirs,
    );
    assert_eq!(conv, vec![char_sounds.join("convention_sfx_1.ogg")]);

    // Unknown custom SoundId gracefully resolves to empty without panicking.
    let missing = find_sound_assets_for_id(
        &SoundId::from("does_not_exist"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &sound_dirs,
        &global_dirs,
    );
    assert!(missing.is_empty());

    let _ = std::fs::remove_dir_all(&base);
}

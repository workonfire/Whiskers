use std::fs::File;
use std::path::PathBuf;

use rodio::{Decoder, Source};

use super::*;

fn repo_sounds_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/sounds")
}

#[test]
fn bundled_wav_assets_exist_and_decode_for_all_builtin_ids_and_profiles() {
    let global_dirs = vec![repo_sounds_dir()];

    for profile in [
        VoiceProfile::Cat,
        VoiceProfile::Cute,
        VoiceProfile::Dog,
        VoiceProfile::Bird,
        VoiceProfile::Silent,
    ] {
        for raw_id in SoundId::ALL_BUILTIN {
            let sound_id = SoundId::from(raw_id);
            let paths = find_sound_assets_for_id(
                &sound_id,
                profile,
                &SoundsManifest::default(),
                &[],
                &global_dirs,
            );
            if profile == VoiceProfile::Silent && sound_id.is_vocal() {
                assert!(
                    paths.is_empty(),
                    "Silent profile should not resolve global vocal assets for {raw_id}"
                );
                continue;
            }
            assert!(
                !paths.is_empty(),
                "missing bundled audio asset for ({raw_id}, {profile:?})"
            );
            for path in paths {
                let file = File::open(&path)
                    .unwrap_or_else(|e| panic!("failed to open {}: {e}", path.display()));
                let decoder = Decoder::try_from(file)
                    .unwrap_or_else(|e| panic!("failed to decode {}: {e}", path.display()));
                assert!(decoder.sample_rate().get() >= 16_000);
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
fn declarative_sounds_manifest_supports_custom_ids_lists_wildcards_and_skin_overrides() {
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
    std::fs::write(char_sounds.join("undeclared_sfx_1.ogg"), b"fake").unwrap();
    std::fs::write(skin_sounds.join("pacman_1.wav"), b"skin-override").unwrap();

    let mut manifest = SoundsManifest::default();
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
    manifest.entries.insert(
        SoundId::HAPPY.into(),
        SoundSourceSpec::Single("sounds/pacman_1.wav".into()),
    );

    let roots = vec![skin_root.clone(), base.clone()];
    let global_dirs = vec![repo_sounds_dir()];

    // Skin root takes priority when resolving manifest entry.
    let sync = find_sound_assets_for_id(
        &SoundId::from("pacman_sync"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &global_dirs,
    );
    assert_eq!(sync, vec![skin_sounds.join("pacman_1.wav")]);

    // Explicit manifest override works even under VoiceProfile::Silent.
    let silent_override = find_sound_assets_for_id(
        &SoundId::from(SoundId::HAPPY),
        VoiceProfile::Silent,
        &manifest,
        &roots,
        &global_dirs,
    );
    assert_eq!(silent_override, vec![skin_sounds.join("pacman_1.wav")]);

    // Wildcard pattern expands deterministically from character root.
    let typing = find_sound_assets_for_id(
        &SoundId::from("typing_soft"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &global_dirs,
    );
    assert_eq!(
        typing,
        vec![char_sounds.join("keys_a.wav"), char_sounds.join("keys_b.wav")]
    );

    // Undeclared files in `sounds/` are not picked up by convention scanning.
    let undeclared = find_sound_assets_for_id(
        &SoundId::from("undeclared_sfx"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &global_dirs,
    );
    assert!(undeclared.is_empty());

    // Unknown custom SoundId gracefully resolves to empty without panicking.
    let missing = find_sound_assets_for_id(
        &SoundId::from("does_not_exist"),
        VoiceProfile::Cute,
        &manifest,
        &roots,
        &global_dirs,
    );
    assert!(missing.is_empty());

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn distro_character_wav_assets_decode_cleanly() {
    let global_dirs = vec![repo_sounds_dir()];
    for char_id in ["fedora", "debian", "mint"] {
        let char_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../assets/characters/{char_id}"));
        let manifest = whiskers_assets::CharacterManifest::load_from_dir(&char_dir)
            .unwrap_or_else(|e| panic!("{char_id} character.toml should load: {e}"));
        let roots = vec![char_dir];

        for sound_key in manifest.sounds.entries.keys() {
            let paths = find_sound_assets_for_id(
                &SoundId::from(sound_key.as_str()),
                VoiceProfile::Cute,
                &manifest.sounds,
                &roots,
                &global_dirs,
            );
            assert!(
                !paths.is_empty(),
                "{char_id} sound '{sound_key}' resolved to 0 files"
            );
            for path in paths {
                let file = File::open(&path)
                    .unwrap_or_else(|e| panic!("failed to open {}: {e}", path.display()));
                let decoder = Decoder::try_from(file)
                    .unwrap_or_else(|e| panic!("failed to decode {}: {e}", path.display()));
                assert!(decoder.sample_rate().get() >= 16_000);
                assert!(decoder.take(256).count() > 0);
            }
        }
    }
}

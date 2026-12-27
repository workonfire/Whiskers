use std::collections::HashMap;

use crate::{
    CharacterIcons, CharacterManifest, CharacterPreviewAssets, LoadedCharacter, LoadedSkin,
    ResolvedCharacter, SkinManifest, SpriteSheet, WardrobeSprites,
};

const KITTEN_CHARACTER_TOML: &str =
    include_str!("../../../../assets/characters/kitten/character.toml");
const KITTEN_SKIN_DEFAULT_TOML: &str =
    include_str!("../../../../assets/characters/kitten/skins/default/manifest.toml");
const KITTEN_SKIN_CALICO_TOML: &str =
    include_str!("../../../../assets/characters/kitten/skins/calico/manifest.toml");
const KITTEN_SKIN_TUXEDO_TOML: &str =
    include_str!("../../../../assets/characters/kitten/skins/tuxedo/manifest.toml");

macro_rules! embed_svg_anim_sheets {
    ($prefix:literal, $( ($name:literal, $frames:expr) ),* $(,)?) => {{
        let mut map = HashMap::new();
        $(
            let bytes: &[u8] = include_bytes!(concat!("../../../../assets/characters/", $prefix, "/", $name, ".svg"));
            if let Ok(sheet) = SpriteSheet::load_svg_bytes(bytes, 80, 80, $frames) {
                map.insert($name.to_string(), sheet);
            }
        )*
        map
    }};
}

macro_rules! embed_kitten_full_anim_set {
    ($prefix:literal) => {
        embed_svg_anim_sheets!(
            $prefix,
            ("idle", 4),
            ("walk", 4),
            ("sit", 4),
            ("stretch", 4),
            ("dragged", 2),
            ("fall", 2),
            ("land", 2),
            ("petted", 4),
            ("eat", 4),
            ("sleep", 4),
            ("groom", 4),
            ("focus", 4),
            ("mischief", 4),
            ("in_box", 4),
            ("perch", 4),
        )
    };
}

macro_rules! embed_kitten_outfit_anim_set {
    ($prefix:literal) => {
        embed_svg_anim_sheets!(
            $prefix,
            ("idle", 4),
            ("walk", 4),
            ("sit", 4),
            ("stretch", 4),
            ("dragged", 2),
            ("fall", 2),
            ("land", 2),
            ("petted", 4),
            ("eat", 4),
            ("sleep", 4),
            ("groom", 4),
            ("focus", 4),
            ("mischief", 4),
            ("perch", 4),
        )
    };
}

pub fn builtin_kitten_manifest() -> CharacterManifest {
    CharacterManifest::from_toml_str(KITTEN_CHARACTER_TOML)
        .expect("embedded kitten character.toml must be valid")
}

pub(crate) fn builtin_kitten_skin_manifests() -> Vec<SkinManifest> {
    vec![
        SkinManifest::from_toml_str(KITTEN_SKIN_DEFAULT_TOML)
            .expect("embedded kitten default manifest.toml must be valid"),
        SkinManifest::from_toml_str(KITTEN_SKIN_CALICO_TOML)
            .expect("embedded kitten calico manifest.toml must be valid"),
        SkinManifest::from_toml_str(KITTEN_SKIN_TUXEDO_TOML)
            .expect("embedded kitten tuxedo manifest.toml must be valid"),
    ]
}

fn builtin_kitten_accessories() -> HashMap<String, SpriteSheet> {
    let mut accessories = HashMap::new();
    for (name, bytes) in [
        (
            "bandana",
            include_bytes!("../../../../assets/characters/kitten/wardrobe/accessories/bandana.svg")
                .as_slice(),
        ),
        (
            "bowtie",
            include_bytes!("../../../../assets/characters/kitten/wardrobe/accessories/bowtie.svg")
                .as_slice(),
        ),
        (
            "leaf",
            include_bytes!("../../../../assets/characters/kitten/wardrobe/accessories/leaf.svg")
                .as_slice(),
        ),
        (
            "glasses",
            include_bytes!("../../../../assets/characters/kitten/wardrobe/accessories/glasses.svg")
                .as_slice(),
        ),
        (
            "crown",
            include_bytes!("../../../../assets/characters/kitten/wardrobe/accessories/crown.svg")
                .as_slice(),
        ),
        (
            "rainbow_scarf",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/accessories/rainbow_scarf.svg"
            )
            .as_slice(),
        ),
        (
            "star_halo",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/accessories/star_halo.svg"
            )
            .as_slice(),
        ),
    ] {
        if let Ok(sheet) = SpriteSheet::load_svg_bytes(bytes, 80, 80, 1) {
            accessories.insert(name.to_string(), sheet);
        }
    }
    accessories
}

fn builtin_kitten_wardrobe() -> WardrobeSprites {
    let mut outfits = HashMap::new();
    outfits.insert(
        "sweater".to_string(),
        embed_kitten_outfit_anim_set!("kitten/wardrobe/outfits/sweater"),
    );
    outfits.insert(
        "raincoat".to_string(),
        embed_kitten_outfit_anim_set!("kitten/wardrobe/outfits/raincoat"),
    );
    outfits.insert(
        "pajamas".to_string(),
        embed_kitten_outfit_anim_set!("kitten/wardrobe/outfits/pajamas"),
    );
    outfits.insert(
        "cape".to_string(),
        embed_kitten_outfit_anim_set!("kitten/wardrobe/outfits/cape"),
    );
    outfits.insert(
        "rainbow_cape".to_string(),
        embed_kitten_outfit_anim_set!("kitten/wardrobe/outfits/rainbow_cape"),
    );
    outfits.insert(
        "royal_cape".to_string(),
        embed_kitten_outfit_anim_set!("kitten/wardrobe/outfits/royal_cape"),
    );

    WardrobeSprites {
        outfits,
        accessories: builtin_kitten_accessories(),
        accessory_animation_sprites: HashMap::new(),
    }
}

pub fn builtin_kitten() -> LoadedCharacter {
    let manifest = builtin_kitten_manifest();

    let mut default_m = SkinManifest::from_toml_str(KITTEN_SKIN_DEFAULT_TOML)
        .expect("embedded kitten default manifest.toml must be valid");
    default_m.inherit_animations(&manifest);

    let mut calico_m = SkinManifest::from_toml_str(KITTEN_SKIN_CALICO_TOML)
        .expect("embedded kitten calico manifest.toml must be valid");
    calico_m.inherit_animations(&manifest);

    let mut tuxedo_m = SkinManifest::from_toml_str(KITTEN_SKIN_TUXEDO_TOML)
        .expect("embedded kitten tuxedo manifest.toml must be valid");
    tuxedo_m.inherit_animations(&manifest);

    let skins = vec![
        LoadedSkin {
            manifest: default_m,
            root_dir: None,
            sheets: embed_kitten_full_anim_set!("kitten/skins/default/sprites"),
        },
        LoadedSkin {
            manifest: calico_m,
            root_dir: None,
            sheets: embed_kitten_full_anim_set!("kitten/skins/calico/sprites"),
        },
        LoadedSkin {
            manifest: tuxedo_m,
            root_dir: None,
            sheets: embed_kitten_full_anim_set!("kitten/skins/tuxedo/sprites"),
        },
    ];

    LoadedCharacter {
        manifest,
        root_dir: None,
        skins,
        wardrobe: builtin_kitten_wardrobe(),
        icons: CharacterIcons::default(),
    }
}

pub(crate) fn builtin_kitten_resolved(skin_id: &str) -> Result<ResolvedCharacter, crate::AssetError> {
    let manifest = builtin_kitten_manifest();
    let (skin_toml, sheets) = match skin_id {
        "default" => (
            KITTEN_SKIN_DEFAULT_TOML,
            embed_kitten_full_anim_set!("kitten/skins/default/sprites"),
        ),
        "calico" => (
            KITTEN_SKIN_CALICO_TOML,
            embed_kitten_full_anim_set!("kitten/skins/calico/sprites"),
        ),
        "tuxedo" => (
            KITTEN_SKIN_TUXEDO_TOML,
            embed_kitten_full_anim_set!("kitten/skins/tuxedo/sprites"),
        ),
        other => {
            return Err(crate::AssetError::SkinNotFound {
                character_id: manifest.character.id.clone(),
                skin_id: other.to_string(),
            });
        }
    };
    let mut skin_manifest = SkinManifest::from_toml_str(skin_toml)
        .expect("embedded kitten skin manifest must be valid");
    skin_manifest.inherit_animations(&manifest);

    Ok(ResolvedCharacter {
        manifest,
        character_root: None,
        skin: LoadedSkin {
            manifest: skin_manifest,
            root_dir: None,
            sheets,
        },
        wardrobe: builtin_kitten_wardrobe(),
        icons: CharacterIcons::default(),
    })
}

pub(crate) fn builtin_kitten_preview(skin_id: &str) -> CharacterPreviewAssets {
    let manifest = builtin_kitten_manifest();
    let (skin_toml, idle_bytes): (&str, &[u8]) = match skin_id {
        "calico" => (
            KITTEN_SKIN_CALICO_TOML,
            include_bytes!("../../../../assets/characters/kitten/skins/calico/sprites/idle.svg"),
        ),
        "tuxedo" => (
            KITTEN_SKIN_TUXEDO_TOML,
            include_bytes!("../../../../assets/characters/kitten/skins/tuxedo/sprites/idle.svg"),
        ),
        _ => (
            KITTEN_SKIN_DEFAULT_TOML,
            include_bytes!("../../../../assets/characters/kitten/skins/default/sprites/idle.svg"),
        ),
    };
    let mut skin_manifest =
        SkinManifest::from_toml_str(skin_toml).expect("embedded kitten skin manifest");
    skin_manifest.inherit_animations(&manifest);

    let base_idle = SpriteSheet::load_svg_bytes(idle_bytes, 80, 80, 4).ok();

    let mut outfit_idles = HashMap::new();
    for (id, bytes) in [
        (
            "sweater",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/outfits/sweater/idle.svg"
            )
            .as_slice(),
        ),
        (
            "raincoat",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/outfits/raincoat/idle.svg"
            )
            .as_slice(),
        ),
        (
            "pajamas",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/outfits/pajamas/idle.svg"
            )
            .as_slice(),
        ),
        (
            "cape",
            include_bytes!("../../../../assets/characters/kitten/wardrobe/outfits/cape/idle.svg")
                .as_slice(),
        ),
        (
            "rainbow_cape",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/outfits/rainbow_cape/idle.svg"
            )
            .as_slice(),
        ),
        (
            "royal_cape",
            include_bytes!(
                "../../../../assets/characters/kitten/wardrobe/outfits/royal_cape/idle.svg"
            )
            .as_slice(),
        ),
    ] {
        if let Ok(sheet) = SpriteSheet::load_svg_bytes(bytes, 80, 80, 4) {
            outfit_idles.insert(id.to_string(), sheet);
        }
    }

    CharacterPreviewAssets {
        manifest,
        skin_manifest,
        base_idle,
        outfit_idles,
        accessories: builtin_kitten_accessories(),
    }
}

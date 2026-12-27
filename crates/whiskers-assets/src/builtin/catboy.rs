use std::collections::HashMap;

use crate::{
    CharacterIcons, CharacterManifest, CharacterPreviewAssets, LoadedCharacter, LoadedSkin,
    ResolvedCharacter, SkinManifest, SpriteSheet, WardrobeSprites,
};

const CATBOY_CHARACTER_TOML: &str =
    include_str!("../../../../assets/characters/catboy/character.toml");
const CATBOY_SKIN_DEFAULT_TOML: &str =
    include_str!("../../../../assets/characters/catboy/skins/default/manifest.toml");
const CATBOY_SKIN_SAKURA_TOML: &str =
    include_str!("../../../../assets/characters/catboy/skins/sakura/manifest.toml");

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

macro_rules! embed_catboy_full_anim_set {
    ($prefix:literal) => {
        embed_svg_anim_sheets!(
            $prefix,
            ("idle", 4),
            ("walk", 6),
            ("run", 6),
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

macro_rules! embed_catboy_outfit_anim_set {
    ($prefix:literal) => {
        embed_svg_anim_sheets!(
            $prefix,
            ("idle", 4),
            ("walk", 6),
            ("run", 6),
            ("sit", 4),
            ("stretch", 4),
            ("dragged", 2),
            ("fall", 2),
            ("land", 2),
            ("petted", 4),
            ("eat", 4),
            ("groom", 4),
            ("focus", 4),
            ("mischief", 4),
            ("perch", 4),
        )
    };
}

pub fn builtin_catboy_manifest() -> CharacterManifest {
    CharacterManifest::from_toml_str(CATBOY_CHARACTER_TOML)
        .expect("embedded catboy character.toml must be valid")
}

pub(crate) fn builtin_catboy_skin_manifests() -> Vec<SkinManifest> {
    vec![
        SkinManifest::from_toml_str(CATBOY_SKIN_DEFAULT_TOML)
            .expect("embedded catboy default manifest.toml must be valid"),
        SkinManifest::from_toml_str(CATBOY_SKIN_SAKURA_TOML)
            .expect("embedded catboy sakura manifest.toml must be valid"),
    ]
}

fn builtin_catboy_accessories() -> HashMap<String, SpriteSheet> {
    let mut accessories = HashMap::new();
    for (name, bytes) in [
        (
            "bell",
            include_bytes!("../../../../assets/characters/catboy/wardrobe/accessories/bell.svg")
                .as_slice(),
        ),
        (
            "glasses",
            include_bytes!("../../../../assets/characters/catboy/wardrobe/accessories/glasses.svg")
                .as_slice(),
        ),
        (
            "ribbon",
            include_bytes!("../../../../assets/characters/catboy/wardrobe/accessories/ribbon.svg")
                .as_slice(),
        ),
        (
            "headphones",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/headphones.svg"
            )
            .as_slice(),
        ),
        (
            "rainbow_scarf",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/rainbow_scarf.svg"
            )
            .as_slice(),
        ),
        (
            "star_halo",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/star_halo.svg"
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

fn builtin_catboy_wardrobe() -> WardrobeSprites {
    let mut outfits = HashMap::new();
    outfits.insert(
        "sweater".to_string(),
        embed_catboy_outfit_anim_set!("catboy/wardrobe/outfits/sweater"),
    );
    outfits.insert(
        "pajamas".to_string(),
        embed_catboy_outfit_anim_set!("catboy/wardrobe/outfits/pajamas"),
    );
    outfits.insert(
        "apron".to_string(),
        embed_catboy_outfit_anim_set!("catboy/wardrobe/outfits/apron"),
    );
    outfits.insert(
        "cape".to_string(),
        embed_catboy_outfit_anim_set!("catboy/wardrobe/outfits/cape"),
    );
    outfits.insert(
        "rainbow_hoodie".to_string(),
        embed_catboy_outfit_anim_set!("catboy/wardrobe/outfits/rainbow_hoodie"),
    );
    outfits.insert(
        "royal_cape".to_string(),
        embed_catboy_outfit_anim_set!("catboy/wardrobe/outfits/royal_cape"),
    );

    let mut accessory_animation_sprites: HashMap<String, HashMap<String, SpriteSheet>> =
        HashMap::new();
    for (name, bytes) in [
        (
            "bell",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/bell_side.svg"
            )
            .as_slice(),
        ),
        (
            "glasses",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/glasses_side.svg"
            )
            .as_slice(),
        ),
        (
            "ribbon",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/ribbon_side.svg"
            )
            .as_slice(),
        ),
        (
            "headphones",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/headphones_side.svg"
            )
            .as_slice(),
        ),
        (
            "rainbow_scarf",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/rainbow_scarf_side.svg"
            )
            .as_slice(),
        ),
        (
            "star_halo",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/accessories/star_halo_side.svg"
            )
            .as_slice(),
        ),
    ] {
        if let Ok(sheet) = SpriteSheet::load_svg_bytes(bytes, 80, 80, 1) {
            let mut per_anim = HashMap::new();
            per_anim.insert("walk".to_string(), sheet.clone());
            per_anim.insert("run".to_string(), sheet);
            accessory_animation_sprites.insert(name.to_string(), per_anim);
        }
    }

    WardrobeSprites {
        outfits,
        accessories: builtin_catboy_accessories(),
        accessory_animation_sprites,
    }
}

pub fn builtin_catboy() -> LoadedCharacter {
    let manifest = builtin_catboy_manifest();

    let mut default_skin_manifest = SkinManifest::from_toml_str(CATBOY_SKIN_DEFAULT_TOML)
        .expect("embedded catboy default manifest.toml must be valid");
    default_skin_manifest.inherit_animations(&manifest);

    let mut sakura_skin_manifest = SkinManifest::from_toml_str(CATBOY_SKIN_SAKURA_TOML)
        .expect("embedded catboy sakura manifest.toml must be valid");
    sakura_skin_manifest.inherit_animations(&manifest);

    let default_skin = LoadedSkin {
        manifest: default_skin_manifest,
        root_dir: None,
        sheets: embed_catboy_full_anim_set!("catboy/skins/default/sprites"),
    };
    let sakura_skin = LoadedSkin {
        manifest: sakura_skin_manifest,
        root_dir: None,
        sheets: embed_catboy_full_anim_set!("catboy/skins/sakura/sprites"),
    };

    LoadedCharacter {
        manifest,
        root_dir: None,
        skins: vec![default_skin, sakura_skin],
        wardrobe: builtin_catboy_wardrobe(),
        icons: CharacterIcons::default(),
    }
}

pub(crate) fn builtin_catboy_resolved(skin_id: &str) -> Result<ResolvedCharacter, crate::AssetError> {
    let manifest = builtin_catboy_manifest();
    let (skin_toml, sheets) = match skin_id {
        "default" => (
            CATBOY_SKIN_DEFAULT_TOML,
            embed_catboy_full_anim_set!("catboy/skins/default/sprites"),
        ),
        "sakura" => (
            CATBOY_SKIN_SAKURA_TOML,
            embed_catboy_full_anim_set!("catboy/skins/sakura/sprites"),
        ),
        other => {
            return Err(crate::AssetError::SkinNotFound {
                character_id: manifest.character.id.clone(),
                skin_id: other.to_string(),
            });
        }
    };
    let mut skin_manifest = SkinManifest::from_toml_str(skin_toml)
        .expect("embedded catboy skin manifest must be valid");
    skin_manifest.inherit_animations(&manifest);

    Ok(ResolvedCharacter {
        manifest,
        character_root: None,
        skin: LoadedSkin {
            manifest: skin_manifest,
            root_dir: None,
            sheets,
        },
        wardrobe: builtin_catboy_wardrobe(),
        icons: CharacterIcons::default(),
    })
}

pub(crate) fn builtin_catboy_preview(skin_id: &str) -> CharacterPreviewAssets {
    let manifest = builtin_catboy_manifest();
    let (skin_toml, idle_bytes): (&str, &[u8]) = if skin_id == "sakura" {
        (
            CATBOY_SKIN_SAKURA_TOML,
            include_bytes!("../../../../assets/characters/catboy/skins/sakura/sprites/idle.svg"),
        )
    } else {
        (
            CATBOY_SKIN_DEFAULT_TOML,
            include_bytes!("../../../../assets/characters/catboy/skins/default/sprites/idle.svg"),
        )
    };
    let mut skin_manifest =
        SkinManifest::from_toml_str(skin_toml).expect("embedded catboy skin manifest");
    skin_manifest.inherit_animations(&manifest);

    let base_idle = SpriteSheet::load_svg_bytes(idle_bytes, 80, 80, 4).ok();

    let mut outfit_idles = HashMap::new();
    for (id, bytes) in [
        (
            "sweater",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/outfits/sweater/idle.svg"
            )
            .as_slice(),
        ),
        (
            "pajamas",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/outfits/pajamas/idle.svg"
            )
            .as_slice(),
        ),
        (
            "apron",
            include_bytes!("../../../../assets/characters/catboy/wardrobe/outfits/apron/idle.svg")
                .as_slice(),
        ),
        (
            "cape",
            include_bytes!("../../../../assets/characters/catboy/wardrobe/outfits/cape/idle.svg")
                .as_slice(),
        ),
        (
            "rainbow_hoodie",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/outfits/rainbow_hoodie/idle.svg"
            )
            .as_slice(),
        ),
        (
            "royal_cape",
            include_bytes!(
                "../../../../assets/characters/catboy/wardrobe/outfits/royal_cape/idle.svg"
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
        accessories: builtin_catboy_accessories(),
    }
}

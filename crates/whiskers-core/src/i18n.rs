mod en;
mod pl;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

/// Supported UI & notification languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Pl,
}

impl Language {
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "pl" | "pl_pl" | "pl-pl" | "polish" | "polski" => Some(Self::Pl),
            "en" | "en_us" | "en-us" | "en_gb" | "en-gb" | "english" | "angielski" => {
                Some(Self::En)
            }
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Pl => "pl",
            Self::En => "en",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Pl => "Polski",
            Self::En => "English",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextKey {
    AppTitle,
    TabCare,
    TabShop,
    TabFocus,
    TabSettings,
    QuickMenuTitle,
    StatusConnected,
    StatusDisconnected,
    ActionStartDaemon,
    ActionOpenPanel,
    ActionRefresh,
    ActionShutdownPet,
    ActionFeed,
    ActionPet,
    ActionSleep,
    ActionWake,
    ActionBrush,
    ActionBath,
    ActionHide,
    ActionShow,
    // Wardrobe & Shop
    SectionCharacter,
    LabelCategory,
    LabelCharacter,
    LabelCharacterName,
    ActionRenameCharacter,
    ActionResetName,
    ActionSave,
    ToastNameSaved,
    ToastNameReset,
    WardrobeUnsupportedHint,
    LabelFishCoins,
    SectionShopOutfits,
    SectionShopAccessories,
    SectionShopColors,
    ActionBuy,
    ActionEquip,
    BadgeEquipped,
    ToastNotEnoughCoins,
    PreviewLabel,
    PreviewHoverHint,
    LabelSitOnWindows,
    LabelSitOnWindowsSubtitle,
    StatePerchingOnWindow,
    // Toys
    SectionToys,
    ActionLaserOn,
    ActionLaserOff,
    ActionThrowBall,
    ActionRemoveBall,
    ActionBoxOn,
    ActionBoxOff,
    // Focus / Pomodoro
    SectionPomodoro,
    SectionPomodoroConfig,
    LabelWorkMinutes,
    LabelBreakMinutes,
    LabelCompletedSessions,
    ActionFocusStart,
    ActionFocusPause,
    ActionFocusResume,
    ActionFocusReset,
    PomodoroPhaseIdle,
    PomodoroPhaseWorking,
    PomodoroPhaseBreak,
    PomodoroPhasePaused,
    // Stats
    StatHunger,
    StatEnergy,
    StatMood,
    StatHygiene,
    StatEnergyShort,
    StatMoodShort,
    StatHygieneShort,
    // Care dashboard
    SectionFeeding,
    SectionCareActions,
    WellbeingGreat,
    WellbeingGood,
    WellbeingOkay,
    WellbeingNeedsCare,
    NeedStatusFull,
    NeedStatusPeckish,
    NeedStatusHungry,
    NeedStatusRested,
    NeedStatusTired,
    NeedStatusSleepy,
    NeedStatusRecharging,
    NeedStatusHappy,
    NeedStatusBored,
    NeedStatusSulking,
    NeedStatusClean,
    NeedStatusMessy,
    NeedStatusDirty,
    ShortHunger,
    ShortEnergy,
    ShortMood,
    ShortHygiene,
    ToyStatusActive,
    ToyStatusInactive,
    ToyStatusOnDesktop,
    MenuMainTooltip,
    CareActionSubPet,
    CareActionSubSleep,
    CareActionSubSleeping,
    CareActionSubBrush,
    CareActionSubBath,
    // Sections
    SectionStatus,
    SectionNeeds,
    SectionQuickActions,
    SectionAppearance,
    SectionBehavior,
    SectionSystem,
    SectionGnomeHelper,
    // Labels
    LabelBackend,
    LabelState,
    LabelPosition,
    LabelLanguage,
    LabelSkin,
    LabelScale,
    LabelMoveSpeed,
    LabelOpacity,
    LabelVolume,
    LabelMuted,
    LabelAutoHideFullscreen,
    LabelAutoHideFullscreenSubtitle,
    LabelMonitor,
    LabelMonitorSubtitle,
    MonitorPrimaryAuto,
    MonitorPrimaryTag,
    LabelGnomeStatus,
    GnomeStatusActive,
    GnomeStatusInstalledInactive,
    GnomeStatusNotInstalled,
    ActionInstallGnomeHelper,
    GnomeInstallNeedsRelogin,
    GnomeInstallEnabledNow,
    GnomeNotificationTitle,
    GnomeNotificationBody,
    GnomeNotificationOpenSettings,
    GnomeBannerMissing,
    ActionOpenSettings,
    // Foods
    FoodMilk,
    FoodFish,
    FoodRamen,
    FoodTuna,
    FoodTreat,
    // States
    StateIdle,
    StateWalking,
    StateSitting,
    StateStretching,
    StateDragged,
    StateFalling,
    StateLanding,
    StatePetted,
    StateEating,
    StateSleeping,
    StateGrooming,
    StateBath,
    StateSulking,
    StateChasingLaser,
    StateChasingBall,
    StateInBox,
    StateFocusWorking,
    StateFocusBreak,
    StateMischief,
    // Bubbles / Hints
    BubbleHungry,
    BubbleSleepy,
    BubbleLonely,
    BubbleDirty,
    GnomeExtensionHint,
    // Compact speech-bubble quick menu labels
    QuickTilePet,
    QuickTileSleep,
    QuickTileWake,
    QuickTileBrush,
    QuickTileBath,
    QuickTileLaser,
    QuickTileYarn,
    QuickTileBox,
    QuickFocusIdle,
    QuickFocusWork,
    QuickFocusBreak,
    QuickFocusPaused,
    QuickOpenPanel,
}

pub fn tr(lang: Language, key: TextKey) -> &'static str {
    match lang {
        Language::Pl => pl::tr(key),
        Language::En => en::tr(key),
    }
}

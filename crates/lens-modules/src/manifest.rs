use semver::Version;

// [MDL-02]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub id: &'static str,
    pub name: &'static str,
    pub version: Version,
    pub category: Category,
    pub needs: &'static [Capability],
}

// [MDL-03]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capability {
    PlatformChat,
    PlatformStats,
    PlatformEvents,
    PlatformBroadcastInfo,
    InputDevices,
    Gpu,
    AudioBus,
    Network,
}

impl Capability {
    pub const ALL: [Capability; 8] = [
        Capability::PlatformChat,
        Capability::PlatformStats,
        Capability::PlatformEvents,
        Capability::PlatformBroadcastInfo,
        Capability::InputDevices,
        Capability::Gpu,
        Capability::AudioBus,
        Capability::Network,
    ];
}

// [MDL-04]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Drawing,
    VideoEffects,
    Audio,
    Automation,
    NetworkOutput,
    Display,
    Platforms,
    Aura,
}

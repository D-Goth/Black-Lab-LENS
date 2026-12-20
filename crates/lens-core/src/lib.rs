mod chat_style;
mod config;
mod drawing;
mod groups;
mod scenes;
mod text;

pub use chat_style::{CHAT_MAX_MESSAGES, ChatStyle, GamebarStyle, GlowFollower, is_known_bot};
pub use config::{
    AURA_PORT, Appearance, AudioConfig, AuraConfig, ConfigError, HOTKEYS_MAX, Hotkey, ModuleConfig,
    MonitorConfig, OutputConfig, PlatformsConfig, REPLAY_SECONDS, StripConfig, TwitchConfig,
    UpdatesConfig, UserConfig, WALLPAPER_EXTENSIONS, WALLPAPERS, clean_hotkeys, is_valid_client_id,
    is_wallpaper_file,
};
pub use drawing::{
    DRAW_MAX_POINTS, DRAW_MAX_STROKES, DRAW_MAX_TEXT, DrawError, DrawTool, Drawing, Stroke,
    distance_to_segment,
};
pub use groups::{Group, GroupOp};
pub use scenes::{
    BlendMode, CANVAS_H, CANVAS_W, Filter, FilterKind, FilterParam, InputStyle, KeyGroup,
    MAX_KEY_GROUPS, MAX_TRANSITION_MS, Order, ScaleFilter, Scene, SceneCollection, SceneError,
    SceneItem, SceneOp, Source, SourceKind, Transform, TransformAction,
};
pub use text::{ExternalText, MAX_MESSAGE_CHARS, MAX_TITLE_CHARS, MAX_USERNAME_CHARS};

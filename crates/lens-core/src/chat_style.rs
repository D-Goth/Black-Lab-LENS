use serde::{Deserialize, Serialize};

use crate::scenes::{SceneError, is_hex_color};

pub const CHAT_MAX_MESSAGES: u32 = 30;

const KNOWN_BOTS: [&str; 14] = [
    "nightbot",
    "streamelements",
    "streamlabs",
    "moobot",
    "wizebot",
    "deepbot",
    "ankhbot",
    "coebot",
    "phantombot",
    "fossabot",
    "commanderroot",
    "soundalerts",
    "sery_bot",
    "pretzelrocks",
];

// [COR-70]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatStyle {
    pub layout: String,
    pub anchor: String,
    pub brand: String,
    pub bubble_color: String,
    pub text_color: String,
    pub panel: bool,
    pub fade: bool,
    pub fade_delay: u32,
    pub max_messages: u32,
    pub hide_bots: bool,
    pub glow: bool,
    pub reflet: String,
    pub reflet_color: String,
    pub reflet_int: u32,
    pub reflet_speed: u32,
    pub timestamp: bool,
    pub prevent_clipping: bool,
}

impl Default for ChatStyle {
    fn default() -> Self {
        Self {
            layout: "bubbles".to_owned(),
            anchor: "bottom-left".to_owned(),
            brand: "#ff1654".to_owned(),
            bubble_color: "#121216".to_owned(),
            text_color: "#f4f4f5".to_owned(),
            panel: true,
            fade: true,
            fade_delay: 12,
            max_messages: 12,
            hide_bots: true,
            glow: true,
            reflet: "off".to_owned(),
            reflet_color: String::new(),
            reflet_int: 70,
            reflet_speed: 6,
            timestamp: true,
            prevent_clipping: true,
        }
    }
}

impl ChatStyle {
    // [COR-71]
    pub fn validate(&self) -> Result<(), SceneError> {
        if !matches!(self.layout.as_str(), "bubbles" | "list") {
            return Err(SceneError::InvalidValue("style du chat"));
        }
        if !matches!(
            self.anchor.as_str(),
            "bottom-left" | "bottom-right" | "top-left" | "top-right"
        ) {
            return Err(SceneError::InvalidValue("position du chat"));
        }
        if !matches!(self.reflet.as_str(), "off" | "color" | "rgb") {
            return Err(SceneError::InvalidValue("reflet"));
        }
        if [&self.brand, &self.bubble_color, &self.text_color]
            .iter()
            .any(|c| !is_hex_color(c))
            || (!self.reflet_color.is_empty() && !is_hex_color(&self.reflet_color))
        {
            return Err(SceneError::InvalidValue("couleur"));
        }
        if !(2..=120).contains(&self.fade_delay)
            || !(1..=CHAT_MAX_MESSAGES).contains(&self.max_messages)
            || !(10..=100).contains(&self.reflet_int)
            || !(2..=12).contains(&self.reflet_speed)
        {
            return Err(SceneError::InvalidValue("réglage du chat"));
        }
        Ok(())
    }
}

// [COR-73]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamebarStyle {
    pub model: String,
    pub brand: String,
    pub bg: String,
    pub opacity: u32,
    pub radius: u32,
    pub live_badge: bool,
    pub clock: bool,
    pub glow: bool,
    pub glow_bus: String,
    pub glow_strength: u32,
    pub beat: u32,
    pub reflet: String,
    pub reflet_color: String,
    pub reflet_int: u32,
    pub reflet_speed: u32,
}

impl Default for GamebarStyle {
    fn default() -> Self {
        Self {
            model: "horizontal".to_owned(),
            brand: "#ff1654".to_owned(),
            bg: "#000000".to_owned(),
            opacity: 75,
            radius: 30,
            live_badge: true,
            clock: true,
            glow: false,
            glow_bus: "B1".to_owned(),
            glow_strength: 20,
            beat: 20,
            reflet: "off".to_owned(),
            reflet_color: String::new(),
            reflet_int: 75,
            reflet_speed: 6,
        }
    }
}

impl GamebarStyle {
    // [COR-74]
    pub fn validate(&self) -> Result<(), SceneError> {
        if !matches!(self.model.as_str(), "horizontal" | "vertical") {
            return Err(SceneError::InvalidValue("modèle de la Gamebar"));
        }
        if !matches!(self.reflet.as_str(), "off" | "color" | "rgb") {
            return Err(SceneError::InvalidValue("reflet"));
        }
        if !matches!(self.glow_bus.as_str(), "A1" | "A2" | "B1" | "B2") {
            return Err(SceneError::InvalidValue("bus du glow"));
        }
        if !is_hex_color(&self.brand)
            || !is_hex_color(&self.bg)
            || (!self.reflet_color.is_empty() && !is_hex_color(&self.reflet_color))
        {
            return Err(SceneError::InvalidValue("couleur"));
        }
        if self.opacity > 100
            || self.radius > 50
            || self.glow_strength > 40
            || self.beat > 50
            || !(10..=100).contains(&self.reflet_int)
            || !(2..=12).contains(&self.reflet_speed)
        {
            return Err(SceneError::InvalidValue("réglage de la Gamebar"));
        }
        Ok(())
    }
}

// [COR-75]
#[derive(Debug, Clone, Copy, Default)]
pub struct GlowFollower {
    smooth: f32,
}

impl GlowFollower {
    pub fn step(&mut self, peak: f32, strength: u32, beat: u32) -> f32 {
        let peak = if peak.is_finite() {
            peak.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.smooth = self.smooth * 0.85 + peak * 0.15;
        let kick = (peak - self.smooth * 1.5).max(0.0).powf(1.65) * beat.min(50) as f32 / 10.0;
        let pulse = (self.smooth * 0.3 + kick * 0.4).min(1.0);
        strength.min(40) as f32 / 10.0 * pulse
    }
}

// [COR-72]
pub fn is_known_bot(user: &str) -> bool {
    let lower = user.trim().to_lowercase();
    KNOWN_BOTS.contains(&lower.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_du_chat() {
        let mut s = ChatStyle::default();
        assert!(s.validate().is_ok());
        s.reflet = "rgb".into();
        s.reflet_color = "#00ff88".into();
        assert!(s.validate().is_ok());
        s.reflet = "arc-en-ciel".into();
        assert!(s.validate().is_err());
        s.reflet = "off".into();
        s.fade_delay = 1;
        assert!(s.validate().is_err());
        s.fade_delay = 12;
        s.brand = "rose".into();
        assert!(s.validate().is_err());
        s.brand = "#FF1654".into();
        s.max_messages = 31;
        assert!(s.validate().is_err());
        let old: ChatStyle = serde_json::from_str(r#"{"layout":"list"}"#).unwrap();
        assert_eq!(old.layout, "list");
        assert_eq!(old.fade_delay, 12);
        assert!(old.validate().is_ok());
    }

    #[test]
    fn style_de_la_gamebar() {
        let mut g = GamebarStyle::default();
        assert!(g.validate().is_ok());
        g.model = "vertical".into();
        g.glow = true;
        g.glow_bus = "A1".into();
        assert!(g.validate().is_ok());
        g.glow_bus = "C3".into();
        assert!(g.validate().is_err());
        g.glow_bus = "B1".into();
        g.opacity = 101;
        assert!(g.validate().is_err());
        g.opacity = 0;
        g.bg = "noir".into();
        assert!(g.validate().is_err());
    }

    #[test]
    fn glow_qui_suit_le_son() {
        let mut g = GlowFollower::default();
        assert_eq!(g.step(0.0, 20, 20), 0.0);
        let first = g.step(1.0, 20, 20);
        assert!(first > 0.0 && first <= 2.0);
        for _ in 0..200 {
            g.step(0.5, 20, 20);
        }
        let steady = g.step(0.5, 20, 20);
        let kick = g.step(1.0, 20, 20);
        assert!(kick > steady);
        assert_eq!(g.step(f32::NAN, 0, 20), 0.0);
        for _ in 0..200 {
            g.step(0.0, 20, 20);
        }
        assert!(g.step(0.0, 20, 20) < 0.01);
    }

    #[test]
    fn bots_connus() {
        assert!(is_known_bot("Nightbot"));
        assert!(is_known_bot(" StreamElements "));
        assert!(!is_known_bot("dgoth"));
    }
}

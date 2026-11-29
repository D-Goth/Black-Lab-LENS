use crate::AudioError;
use crate::dsp::{db_to_gain, fader_to_db};

// [AUD-14]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bus {
    A1,
    A2,
    B1,
    B2,
}

impl Bus {
    pub const ALL: [Bus; 4] = [Bus::A1, Bus::A2, Bus::B1, Bus::B2];

    fn bit(self) -> u8 {
        match self {
            Bus::A1 => 0b0001,
            Bus::A2 => 0b0010,
            Bus::B1 => 0b0100,
            Bus::B2 => 0b1000,
        }
    }

    pub fn is_monitor(self) -> bool {
        matches!(self, Bus::A1 | Bus::A2)
    }

    pub fn index(self) -> usize {
        match self {
            Bus::A1 => 0,
            Bus::A2 => 1,
            Bus::B1 => 2,
            Bus::B2 => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Bus::A1 => "A1",
            Bus::A2 => "A2",
            Bus::B1 => "B1",
            Bus::B2 => "B2",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Bus::ALL.into_iter().find(|b| b.label() == raw)
    }
}

// [AUD-15]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BusSet(u8);

impl BusSet {
    pub fn from_bits(bits: u8) -> Self {
        Self(bits & 0b1111)
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn contains(self, bus: Bus) -> bool {
        self.0 & bus.bit() != 0
    }

    pub fn with(self, bus: Bus, on: bool) -> Self {
        if on {
            Self(self.0 | bus.bit())
        } else {
            Self(self.0 & !bus.bit())
        }
    }

    pub fn of(buses: &[Bus]) -> Self {
        buses
            .iter()
            .fold(Self::default(), |set, b| set.with(*b, true))
    }
}

// [AUD-16]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Microphone,
    Line,
    Desktop,
    Application,
    Aura,
}

impl ChannelRole {
    // [AUD-28]
    pub fn input_role(key: &str) -> Option<Self> {
        match key {
            "mic" => Some(Self::Microphone),
            "line" => Some(Self::Line),
            _ => None,
        }
    }

    // [AUD-51]
    pub fn monitor_blocked(self) -> bool {
        matches!(self, Self::Microphone | Self::Desktop | Self::Application)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Microphone => "mic",
            Self::Line => "line",
            Self::Desktop => "desktop",
            Self::Application => "app",
            Self::Aura => "aura",
        }
    }
}

// [AUD-17]
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStrip {
    pub id: String,
    pub role: ChannelRole,
    pub fader: u8,
    pub muted: bool,
    buses: BusSet,
}

impl ChannelStrip {
    // [AUD-18]
    pub fn new(id: impl Into<String>, role: ChannelRole) -> Self {
        let buses = match role {
            ChannelRole::Microphone | ChannelRole::Desktop | ChannelRole::Application => {
                BusSet::of(&[Bus::B1, Bus::B2])
            }
            _ => BusSet::of(&[Bus::A1, Bus::B1, Bus::B2]),
        };
        Self {
            id: id.into(),
            role,
            fader: crate::dsp::FADER_UNITY,
            muted: false,
            buses,
        }
    }

    // [AUD-19]
    pub fn restore(mut self, fader: u8, muted: bool, bits: u8) -> Self {
        self.fader = fader.min(crate::dsp::FADER_MAX);
        self.muted = muted;
        self.buses = Self::allowed(self.role, BusSet::from_bits(bits));
        self
    }

    fn allowed(role: ChannelRole, set: BusSet) -> BusSet {
        if role.monitor_blocked() {
            set.with(Bus::A1, false).with(Bus::A2, false)
        } else {
            set
        }
    }

    pub fn buses(&self) -> BusSet {
        self.buses
    }

    // [AUD-29]
    pub fn set_role(&mut self, role: ChannelRole) {
        self.role = role;
        self.buses = Self::allowed(role, self.buses);
    }

    // [AUD-20]
    pub fn set_route(&mut self, bus: Bus, on: bool) -> Result<(), AudioError> {
        if on && bus.is_monitor() && self.role == ChannelRole::Microphone {
            return Err(AudioError::MicMonitorBlocked);
        }
        if on && bus.is_monitor() && self.role.monitor_blocked() {
            return Err(AudioError::SystemMonitorBlocked);
        }
        self.buses = self.buses.with(bus, on);
        Ok(())
    }

    pub fn gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            db_to_gain(fader_to_db(self.fader))
        }
    }
}

// [AUD-21]
pub fn mix_block(strips: &[ChannelStrip], inputs: &[&[f32]], outputs: &mut [Vec<f32>; 4]) {
    let len = inputs.iter().map(|i| i.len()).max().unwrap_or(0);
    for out in outputs.iter_mut() {
        out.clear();
        out.resize(len, 0.0);
    }
    for (strip, input) in strips.iter().zip(inputs) {
        let gain = strip.gain();
        if gain == 0.0 {
            continue;
        }
        let buses = ChannelStrip::allowed(strip.role, strip.buses);
        for bus in Bus::ALL {
            if !buses.contains(bus) {
                continue;
            }
            for (o, s) in outputs[bus.index()].iter_mut().zip(input.iter()) {
                *o += s * gain;
            }
        }
    }
}

// [AUD-52]
pub fn mix_where(
    strips: &[ChannelStrip],
    inputs: &[&[f32]],
    bus: Bus,
    keep: impl Fn(ChannelRole) -> bool,
    out: &mut Vec<f32>,
) {
    let len = inputs.iter().map(|i| i.len()).max().unwrap_or(0);
    out.clear();
    out.resize(len, 0.0);
    for (strip, input) in strips.iter().zip(inputs) {
        let gain = strip.gain();
        if gain == 0.0
            || !keep(strip.role)
            || !ChannelStrip::allowed(strip.role, strip.buses).contains(bus)
        {
            continue;
        }
        for (o, s) in out.iter_mut().zip(input.iter()) {
            *o += s * gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piste_micros_separee() {
        let mic = ChannelStrip::new("micro", ChannelRole::Microphone);
        let pc = ChannelStrip::new("pc", ChannelRole::Desktop);
        assert!(!pc.buses().contains(Bus::A1));
        let mut pc_bad = pc.clone();
        assert!(pc_bad.set_route(Bus::A1, true).is_err());
        let a = [0.5f32; 4];
        let b = [0.25f32; 4];
        let mut out = Vec::new();
        mix_where(
            &[mic, pc],
            &[&a, &b],
            Bus::B2,
            |r| r == ChannelRole::Microphone,
            &mut out,
        );
        let g = db_to_gain(fader_to_db(crate::dsp::FADER_UNITY));
        assert!((out[0] - 0.5 * g).abs() < 1e-6);
    }

    #[test]
    fn ligne_ecoutable_et_retour_micro_securise() {
        let mut ch = ChannelStrip::new("platine", ChannelRole::Microphone);
        ch.set_role(ChannelRole::Line);
        assert!(ch.set_route(Bus::A1, true).is_ok());
        assert!(ch.buses().contains(Bus::A1));
        ch.set_role(ChannelRole::Microphone);
        assert!(!ch.buses().contains(Bus::A1));
        assert!(ch.set_route(Bus::A1, true).is_err());
        assert_eq!(ChannelRole::input_role("line"), Some(ChannelRole::Line));
        assert_eq!(ChannelRole::input_role("desktop"), None);
    }

    #[test]
    fn le_micro_part_vers_le_stream_jamais_vers_le_casque() {
        let mic = ChannelStrip::new("micro", ChannelRole::Microphone);
        assert!(mic.buses().contains(Bus::B1));
        assert!(!mic.buses().contains(Bus::A1));
        assert!(!mic.buses().contains(Bus::A2));
    }

    #[test]
    fn router_le_micro_vers_a1_est_refuse() {
        let mut mic = ChannelStrip::new("micro", ChannelRole::Microphone);
        assert!(matches!(
            mic.set_route(Bus::A1, true),
            Err(AudioError::MicMonitorBlocked)
        ));
        assert!(mic.set_route(Bus::B2, false).is_ok());
    }

    #[test]
    fn une_config_trafiquee_ne_peut_pas_renvoyer_le_micro_au_casque() {
        let mic = ChannelStrip::new("micro", ChannelRole::Microphone).restore(84, false, 0b1111);
        assert!(!mic.buses().contains(Bus::A1));
        assert!(mic.buses().contains(Bus::B1));
    }

    #[test]
    fn mixage_vers_les_bus() {
        let mic = ChannelStrip::new("micro", ChannelRole::Microphone).restore(
            crate::FADER_UNITY,
            false,
            BusSet::of(&[Bus::B1]).bits(),
        );
        let desk = ChannelStrip::new("platine", ChannelRole::Line).restore(
            crate::FADER_UNITY,
            false,
            BusSet::of(&[Bus::A1, Bus::B1]).bits(),
        );
        let mut out: [Vec<f32>; 4] = Default::default();
        mix_block(&[mic, desk], &[&[0.5, 0.5], &[0.25, 0.25]], &mut out);
        let g = db_to_gain(fader_to_db(crate::FADER_UNITY));
        assert!((out[Bus::A1.index()][0] - 0.25 * g).abs() < 1e-5);
        assert!((out[Bus::B1.index()][0] - 0.75 * g).abs() < 1e-5);
        assert_eq!(out[Bus::B2.index()][0], 0.0);
    }

    #[test]
    fn une_entree_coupee_n_ajoute_rien() {
        let mut desk = ChannelStrip::new("bureau", ChannelRole::Desktop);
        desk.muted = true;
        let mut out: [Vec<f32>; 4] = Default::default();
        mix_block(&[desk], &[&[1.0; 8]], &mut out);
        assert!(out.iter().all(|b| b.iter().all(|s| *s == 0.0)));
    }
}

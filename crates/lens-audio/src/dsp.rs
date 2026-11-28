// [AUD-02]
pub const MIN_DB: f32 = -60.0;
pub const MAX_DB: f32 = 12.0;
pub const FADER_MAX: u8 = 100;
pub const FADER_UNITY: u8 = 84;
const SILENCE_DB: f32 = -100.0;

// [AUD-03]
pub fn fader_to_db(position: u8) -> f32 {
    let p = position.min(FADER_MAX);
    if p == 0 {
        return f32::NEG_INFINITY;
    }
    MIN_DB + f32::from(p - 1) * (MAX_DB - MIN_DB) / f32::from(FADER_MAX - 1)
}

// [AUD-04]
pub fn db_to_fader(db: f32) -> u8 {
    if !db.is_finite() || db < MIN_DB {
        return 0;
    }
    let ratio = (db.min(MAX_DB) - MIN_DB) / (MAX_DB - MIN_DB);
    (1.0 + ratio * f32::from(FADER_MAX - 1)).round() as u8
}

// [AUD-05]
pub fn db_to_gain(db: f32) -> f32 {
    if db == f32::NEG_INFINITY {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

pub fn gain_to_db(gain: f32) -> f32 {
    if gain <= 0.0 || !gain.is_finite() {
        SILENCE_DB
    } else {
        (20.0 * gain.log10()).max(SILENCE_DB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fader_a_zero_coupe_le_son() {
        assert_eq!(db_to_gain(fader_to_db(0)), 0.0);
    }

    #[test]
    fn bornes_du_fader() {
        assert!((fader_to_db(1) - MIN_DB).abs() < 1e-4);
        assert!((fader_to_db(FADER_MAX) - MAX_DB).abs() < 1e-4);
    }

    #[test]
    fn la_position_unite_est_proche_de_0_db() {
        assert!(fader_to_db(FADER_UNITY).abs() < 0.5);
    }

    #[test]
    fn aller_retour_fader_db() {
        for p in [1u8, 20, 50, FADER_UNITY, 100] {
            assert_eq!(db_to_fader(fader_to_db(p)), p);
        }
    }

    #[test]
    fn gain_et_decibels() {
        assert!((db_to_gain(-6.0) - 0.501).abs() < 0.001);
        assert!((gain_to_db(1.0)).abs() < 1e-6);
        assert_eq!(gain_to_db(0.0), -100.0);
    }
}

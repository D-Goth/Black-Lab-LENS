use std::fmt;

// [COR-01]
pub const MAX_USERNAME_CHARS: usize = 64;
pub const MAX_MESSAGE_CHARS: usize = 500;
pub const MAX_TITLE_CHARS: usize = 140;

// [COR-02]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalText(String);

impl ExternalText {
    // [COR-03]
    pub fn new(raw: &str, max_chars: usize) -> Self {
        let cleaned: String = raw
            .chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .filter(|c| !c.is_control() && !is_invisible_format(*c))
            .collect();
        let trimmed = cleaned.trim();
        Self(trimmed.chars().take(max_chars).collect())
    }

    pub fn username(raw: &str) -> Self {
        Self::new(raw, MAX_USERNAME_CHARS)
    }

    pub fn message(raw: &str) -> Self {
        Self::new(raw, MAX_MESSAGE_CHARS)
    }

    pub fn title(raw: &str) -> Self {
        Self::new(raw, MAX_TITLE_CHARS)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

// [COR-04]
fn is_invisible_format(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

// [COR-12]
impl serde::Serialize for ExternalText {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl fmt::Display for ExternalText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retire_les_caracteres_de_controle() {
        let t = ExternalText::message("salut\u{0007}\u{0000} toi");
        assert_eq!(t.as_str(), "salut toi");
    }

    #[test]
    fn retire_les_inversions_de_sens_bidi() {
        let t = ExternalText::username("adm\u{202E}nimda");
        assert_eq!(t.as_str(), "admnimda");
    }

    #[test]
    fn remplace_les_retours_ligne_par_des_espaces() {
        let t = ExternalText::message("ligne 1\nligne 2\r\n");
        assert_eq!(t.as_str(), "ligne 1 ligne 2");
    }

    #[test]
    fn coupe_a_la_longueur_maximale_en_caracteres() {
        let t = ExternalText::new("ééééé", 3);
        assert_eq!(t.as_str(), "ééé");
    }

    #[test]
    fn garde_le_html_tel_quel_sans_l_interpreter() {
        let t = ExternalText::username("<img src=x onerror=alert(1)>");
        assert_eq!(t.to_string(), "<img src=x onerror=alert(1)>");
    }
}

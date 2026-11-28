use lens_modules::{Capability, Category, Manifest, Module, ModuleContext, ModuleError};
use semver::Version;

// [APP-02]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub author: &'static str,
    pub description: &'static str,
    pub needs: &'static [Capability],
    pub default_loaded: bool,
}

// [APP-03]
pub struct BuiltinModule {
    manifest: Manifest,
    running: bool,
}

impl BuiltinModule {
    pub fn from_entry(entry: &CatalogEntry) -> Self {
        Self {
            manifest: Manifest {
                id: entry.id,
                name: entry.name,
                version: Version::new(0, 1, 0),
                category: entry.category,
                needs: entry.needs,
            },
            running: false,
        }
    }
}

impl Module for BuiltinModule {
    fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    fn load(&mut self, ctx: &ModuleContext) -> Result<(), ModuleError> {
        for capability in self.manifest.needs {
            ctx.require(*capability)?;
        }
        self.running = true;
        Ok(())
    }

    fn unload(&mut self) -> Result<(), ModuleError> {
        self.running = false;
        Ok(())
    }

    fn apply_settings(&mut self, _settings: &serde_json::Value) -> Result<(), ModuleError> {
        Ok(())
    }
}

// [APP-04]
pub fn category_label(category: Category) -> &'static str {
    match category {
        Category::Drawing => "Dessin et annotations",
        Category::VideoEffects => "Vidéo et effets",
        Category::Audio => "Audio",
        Category::Automation => "Automatisation",
        Category::NetworkOutput => "Réseau et sorties",
        Category::Display => "Affichage",
        Category::Platforms => "Plateformes",
        Category::Aura => "Liaison Aura",
    }
}

use Capability as C;
use Category as K;

// [APP-05]
pub const CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        id: "surface-dessin",
        name: "Surface de dessin",
        category: K::Drawing,
        author: "Black-Lab",
        description: "Stylo, surligneur, formes, flèches et texte sur l'aperçu, visibles sur le retour et chez les viewers.",
        needs: &[C::Gpu, C::InputDevices],
        default_loaded: true,
    },
    CatalogEntry {
        id: "mixeur",
        name: "Mélangeur multi-bus",
        category: K::Audio,
        author: "Black-Lab",
        description: "Entrées réelles et virtuelles, bus A1/A2 (écoute) et B1/B2 (stream, enregistrement).",
        needs: &[C::AudioBus],
        default_loaded: true,
    },
    CatalogEntry {
        id: "moniteur-visuel",
        name: "Moniteur visuel",
        category: K::Audio,
        author: "Black-Lab",
        description: "Vumètres crête et RMS, loudness LUFS, spectre et goniomètre pour chaque bus.",
        needs: &[C::AudioBus],
        default_loaded: true,
    },
    CatalogEntry {
        id: "status-bar",
        name: "Status Bar",
        category: K::Display,
        author: "D-Goth",
        description: "Santé machine en temps réel : CPU, GPU, RAM, ENC, DROP, NET, CONG, avec historique et seuils.",
        needs: &[],
        default_loaded: true,
    },
    CatalogEntry {
        id: "chat",
        name: "Chat unifié",
        category: K::Platforms,
        author: "Black-Lab",
        description: "Twitch, YouTube et Kick dans un seul fil, réponse sur toutes les plateformes.",
        needs: &[C::PlatformChat],
        default_loaded: true,
    },
    CatalogEntry {
        id: "infos-diffusion",
        name: "Informations de diffusion",
        category: K::Platforms,
        author: "Black-Lab",
        description: "Titre, catégorie et langue du live, modifiables depuis LENS.",
        needs: &[C::PlatformBroadcastInfo],
        default_loaded: true,
    },
    CatalogEntry {
        id: "stats",
        name: "Statistiques live",
        category: K::Platforms,
        author: "Black-Lab",
        description: "Viewers, pic, follows, subs et débit par plateforme.",
        needs: &[C::PlatformStats],
        default_loaded: true,
    },
    CatalogEntry {
        id: "aura-link",
        name: "Aura Link",
        category: K::Aura,
        author: "Black-Lab",
        description: "Relie LENS à BLAST Broadcaster : titre en cours, audio, chat et scènes synchronisés.",
        needs: &[C::Network, C::AudioBus],
        default_loaded: true,
    },
    CatalogEntry {
        id: "input-display",
        name: "Input Display",
        category: K::Display,
        author: "D-Goth",
        description: "Clavier AZERTY/QWERTY, souris et manettes Xbox, PlayStation, Switch affichés à l'écran.",
        needs: &[C::InputDevices],
        default_loaded: true,
    },
    CatalogEntry {
        id: "gamebar",
        name: "Gamebar",
        category: K::Display,
        author: "D-Goth",
        description: "Barre ou colonne : date, heure, viewers, followers, activités, uptime et badge LIVE.",
        needs: &[C::PlatformStats, C::PlatformEvents],
        default_loaded: true,
    },
    CatalogEntry {
        id: "multi-diffusion",
        name: "Multi-diffusion",
        category: K::NetworkOutput,
        author: "Black-Lab",
        description: "Diffuse en même temps vers Twitch, YouTube et Kick.",
        needs: &[C::Network],
        default_loaded: true,
    },
    CatalogEntry {
        id: "mouvements",
        name: "Mouvements et animations",
        category: K::VideoEffects,
        author: "Équivalent Move",
        description: "Anime position, taille et réglages des sources entre deux scènes ou sur raccourci.",
        needs: &[C::Gpu],
        default_loaded: true,
    },
    CatalogEntry {
        id: "overlay-builder",
        name: "Overlay Builder",
        category: K::Display,
        author: "black-lab.fr",
        description: "Importe les overlays créés sur black-lab.fr comme sources natives.",
        needs: &[C::PlatformChat],
        default_loaded: false,
    },
    CatalogEntry {
        id: "stinger",
        name: "Transitions Stinger",
        category: K::VideoEffects,
        author: "Black-Lab",
        description: "Transitions vidéo avec point de coupe, alpha et son.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "ndi",
        name: "Flux réseau NDI",
        category: K::NetworkOutput,
        author: "Équivalent DistroAV",
        description: "Envoie et reçoit audio et vidéo entre machines du réseau local.",
        needs: &[C::Network],
        default_loaded: false,
    },
    CatalogEntry {
        id: "detourage",
        name: "Détourage IA",
        category: K::VideoEffects,
        author: "Équivalent Background Removal",
        description: "Retire ou floute le fond de la webcam sans fond vert.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "automate",
        name: "Automate de scènes",
        category: K::Automation,
        author: "Équivalent Advanced Scene Switcher",
        description: "Règles « si… alors… » sur la fenêtre active, l'heure, l'audio ou un événement BLAST.",
        needs: &[],
        default_loaded: false,
    },
    CatalogEntry {
        id: "source-record",
        name: "Enregistrement par source",
        category: K::NetworkOutput,
        author: "Équivalent Source Record",
        description: "Enregistre une source seule en parallèle du programme.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "canevas-vertical",
        name: "Canevas vertical",
        category: K::VideoEffects,
        author: "Équivalent Aitum Vertical",
        description: "Second canevas 9:16 lié aux scènes horizontales.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "shaders",
        name: "Filtres shaders",
        category: K::VideoEffects,
        author: "Équivalent shaderfilter / StreamFX",
        description: "Flou, transformation 3D, LUT et shaders personnalisés sur le GPU.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "vst3",
        name: "Hôte VST3",
        category: K::Audio,
        author: "Équivalent atkAudio",
        description: "Effets VST3 sur n'importe quel bus, avec contrôle MIDI.",
        needs: &[C::AudioBus],
        default_loaded: false,
    },
    CatalogEntry {
        id: "scopes",
        name: "Scopes vidéo",
        category: K::VideoEffects,
        author: "Équivalent obs-scopes",
        description: "Vectorscope, forme d'onde, histogramme, zébras et focus peaking.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "replay",
        name: "Replay instantané",
        category: K::NetworkOutput,
        author: "Équivalent Instant Replay",
        description: "Rejoue à l'antenne les dernières secondes sur un raccourci.",
        needs: &[C::Gpu],
        default_loaded: false,
    },
    CatalogEntry {
        id: "transition-table",
        name: "Table de transitions",
        category: K::Automation,
        author: "Équivalent Transition Table",
        description: "Choisit la transition selon la scène de départ et d'arrivée.",
        needs: &[],
        default_loaded: false,
    },
    CatalogEntry {
        id: "source-switcher",
        name: "Sélecteur de source",
        category: K::Automation,
        author: "Équivalent Source Switcher",
        description: "Une source qui alterne entre plusieurs autres sur minuterie ou raccourci.",
        needs: &[],
        default_loaded: false,
    },
    CatalogEntry {
        id: "zoom-suiveur",
        name: "Zoom suiveur",
        category: K::VideoEffects,
        author: "Équivalent Zoom to Mouse",
        description: "Suit la souris et zoome en douceur sur la zone utile.",
        needs: &[C::Gpu, C::InputDevices],
        default_loaded: false,
    },
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn les_identifiants_du_catalogue_sont_uniques() {
        let ids: BTreeSet<_> = CATALOG.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), CATALOG.len());
    }

    #[test]
    fn un_module_integre_refuse_une_capacite_non_accordee() {
        let mut registry = lens_modules::Registry::new([]);
        let entry = CATALOG.iter().find(|e| e.id == "chat").unwrap();
        registry
            .register(
                Box::new(BuiltinModule::from_entry(entry)),
                serde_json::Value::Null,
            )
            .unwrap();
        assert!(registry.load("chat").is_err());
    }
}

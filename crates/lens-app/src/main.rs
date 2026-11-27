use lens_core::UserConfig;
use lens_modules::{Capability, Registry};
use lens_platforms::Platform;

// [APP-01]
fn main() -> anyhow::Result<()> {
    let config = UserConfig::default();
    let registry = Registry::new(Capability::ALL);
    let platforms: Vec<&str> = Platform::ALL.iter().map(|p| p.label()).collect();

    println!("Black-Lab LENS {}", env!("CARGO_PKG_VERSION"));
    println!(
        "Modules : {} enregistré(s), {} chargé(s)",
        registry.len(),
        registry.loaded_count()
    );
    println!("Plateformes prévues : {}", platforms.join(", "));
    println!(
        "Glassmorphisme : {}",
        if config.appearance.glass {
            "activé"
        } else {
            "désactivé"
        }
    );
    Ok(())
}

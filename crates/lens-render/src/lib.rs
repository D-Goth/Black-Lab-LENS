mod gpu;
mod params;
mod sources;

pub use gpu::{Compositor, Frame};
pub use params::{Canvas, item_uniform, uv_rect};
pub use sources::{color_image, decode_image, parse_hex_color};

use thiserror::Error;

// [RND-10]
#[derive(Debug, Error)]
pub enum RenderError {
    #[error("aucune carte graphique utilisable : {0}")]
    NoAdapter(String),
    #[error("carte graphique indisponible : {0}")]
    Device(String),
    #[error("taille d'image invalide")]
    Size,
    #[error("image illisible : {0}")]
    Image(String),
}

mod chat;
mod draw;
mod fx;
mod gamebar;
mod gpu;
mod input;
mod overlay;
mod params;
mod readout;
mod sketch;
mod sources;

pub use chat::{ChatLook, chat_look, chat_tick, render_chat};
pub use draw::{Canvas2D, measure, system_font, wrap};
pub use fx::{Reflet, RefletLook};
pub use gamebar::{GamebarLook, gamebar_look, gamebar_tick, render_gamebar};
pub use gpu::{Compositor, Frame, ProgramView, Transition, transition_layers};
pub use input::{InputLook, input_look, render_input};
pub use overlay::{ChatLine, OverlayData, render_notice, render_text, uptime};
pub use params::{Canvas, item_uniform, uv_rect};
pub use readout::Planar;
pub use sketch::render_drawing;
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

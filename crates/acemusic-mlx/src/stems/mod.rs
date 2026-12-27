//! Pure-Rust + Metal Suno 2/4/12/16-stem BS-RoFormer track separation pipeline.

mod apportion;
pub mod audio_file;
pub mod chunking;
mod delivery;
mod model_rate;
pub mod roformer_forward;
pub mod roformer_weights;
pub mod separator;
pub mod taxonomy;

pub use audio_file::{read_audio_stereo, sanitize_stem_filename, write_stem_wav_f32_atomic};
pub use separator::{HierarchicalRoFormerSeparator, SeparatedStem};
pub use taxonomy::StemMode;

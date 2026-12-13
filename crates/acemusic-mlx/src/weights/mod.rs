//! Pure-Rust safetensors I/O, zero-PyTorch ZIP/Pickle `.ckpt` converter, and stem model manager.

pub mod pickle_ckpt;
mod pickle_vm;
pub mod roformer_convert;
pub mod safetensors_io;
pub mod zip_reader;

pub use roformer_convert::{
    convert_bs_roformer_to_safetensors, ensure_roformer_stem_weights, RoformerConvertMeta,
};
pub use safetensors_io::{write_safetensors_atomic, OutTensor, SafetensorsFile, TensorDtype};

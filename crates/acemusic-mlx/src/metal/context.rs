//! Shared Metal device, command queue, precompiled MSL compute pipelines, and zero-copy buffer helpers.

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;

use half::f16;
use metal::{
    Buffer, CommandQueue, CompileOptions, ComputeCommandEncoderRef, ComputePipelineState, Device,
    MTLResourceOptions, MTLSize,
};

const DSP_SHADER_SRC: &str = include_str!("../shaders/dsp_stft_resample.metal");
const ROFORMER_SHADER_SRC: &str = include_str!("../shaders/roformer_ops.metal");

const KERNEL_NAMES: &[&str] = &[
    "oxi_stft_2048",
    "oxi_irfft_2048",
    "oxi_istft_overlap_add_2048",
    "oxi_polyphase_resample_1d",
    "oxi_complex_wiener_apportion",
    "oxi_pack_stft_features",
    "oxi_csr_band_rmsnorm_fp16",
    "oxi_csr_band_mma_gemm",
    "oxi_rmsnorm_f32_to_f16",
    "oxi_rmsnorm_f32",
    "oxi_transpose_3d_f32",
    "oxi_batched_gemm_f16",
    "oxi_flash_rope_gated_attn_d64",
    "oxi_gather_bands_f16",
    "oxi_transpose_mask_hidden",
    "oxi_glu_scatter_masks",
    "oxi_apply_complex_masks",
    "oxi_fold_stem_groups",
];

#[derive(Debug, thiserror::Error)]
pub enum StemError {
    #[error("Metal GPU error: {0}")]
    Metal(String),
    #[error("Weight error: {0}")]
    Weights(String),
    #[error("Audio I/O error: {0}")]
    Audio(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Stem separation cancelled")]
    Cancelled,
}

pub type StemResult<T> = Result<T, StemError>;

pub struct MetalContext {
    device: Device,
    queue: CommandQueue,
    pipelines: HashMap<&'static str, ComputePipelineState>,
    hann_2048: Buffer,
}

impl MetalContext {
    pub fn new() -> StemResult<Self> {
        objc::rc::autoreleasepool(|| {
            let device = Device::system_default()
                .ok_or_else(|| StemError::Metal("No Apple Silicon Metal GPU found".into()))?;
            let queue = device.new_command_queue();

            let opts = CompileOptions::new();
            let combined_src = format!("{DSP_SHADER_SRC}\n{ROFORMER_SHADER_SRC}");
            let library = device
                .new_library_with_source(&combined_src, &opts)
                .map_err(StemError::Metal)?;

            let mut pipelines = HashMap::with_capacity(KERNEL_NAMES.len());
            for &name in KERNEL_NAMES {
                let func = library
                    .get_function(name, None)
                    .map_err(|e| StemError::Metal(format!("kernel {name}: {e}")))?;
                let pso = device
                    .new_compute_pipeline_state_with_function(&func)
                    .map_err(|e| StemError::Metal(format!("pipeline {name}: {e}")))?;
                pipelines.insert(name, pso);
            }

            let hann_vec: Vec<f32> = (0..2048)
                .map(|k| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * (k as f32) / 2048.0).cos())
                .collect();
            let hann_2048 = alloc_slice_buffer(&device, &hann_vec);

            Ok(Self {
                device,
                queue,
                pipelines,
                hann_2048,
            })
        })
    }

    pub fn device(&self) -> &Device {
        &self.device
    }

    pub fn queue(&self) -> &CommandQueue {
        &self.queue
    }

    pub fn hann_2048(&self) -> &Buffer {
        &self.hann_2048
    }

    pub fn pipeline(&self, name: &str) -> StemResult<&ComputePipelineState> {
        self.pipelines
            .get(name)
            .ok_or_else(|| StemError::Metal(format!("Missing compiled pipeline: {name}")))
    }

    pub fn alloc_empty(&self, byte_len: usize) -> Buffer {
        let len = byte_len.max(16) as u64;
        self.device
            .new_buffer(len, MTLResourceOptions::StorageModeShared)
    }

    pub fn ensure_buffer(&self, slot: &mut Option<Buffer>, min_bytes: usize) {
        let needed = min_bytes.max(16) as u64;
        let realloc = match slot {
            Some(buf) => buf.length() < needed,
            None => true,
        };
        if realloc {
            *slot = Some(
                self.device
                    .new_buffer(needed, MTLResourceOptions::StorageModeShared),
            );
        }
    }

    pub fn alloc_f32(&self, data: &[f32]) -> Buffer {
        alloc_slice_buffer(&self.device, data)
    }

    pub fn alloc_f16(&self, data: &[f16]) -> Buffer {
        alloc_slice_buffer(&self.device, data)
    }

    pub fn alloc_i32(&self, data: &[i32]) -> Buffer {
        alloc_slice_buffer(&self.device, data)
    }
}

fn alloc_slice_buffer<T: Copy>(device: &Device, data: &[T]) -> Buffer {
    if data.is_empty() {
        return device.new_buffer(16, MTLResourceOptions::StorageModeShared);
    }
    let byte_len = std::mem::size_of_val(data) as u64;
    device.new_buffer_with_data(
        data.as_ptr() as *const c_void,
        byte_len,
        MTLResourceOptions::StorageModeShared,
    )
}

pub fn read_buffer_vec<T: Copy>(buf: &Buffer, count: usize) -> Vec<T> {
    assert!(buf.length() as usize >= count * size_of::<T>());
    let ptr = buf.contents() as *const T;
    let slice = unsafe { std::slice::from_raw_parts(ptr, count) };
    slice.to_vec()
}

pub fn set_params<P: Copy>(enc: &ComputeCommandEncoderRef, index: u64, params: &P) {
    enc.set_bytes(
        index,
        size_of::<P>() as u64,
        params as *const P as *const c_void,
    );
}

pub fn dispatch_1d(enc: &ComputeCommandEncoderRef, total_threads: usize) {
    if total_threads == 0 {
        return;
    }
    let groups = total_threads.div_ceil(256) as u64;
    enc.dispatch_thread_groups(MTLSize::new(groups, 1, 1), MTLSize::new(256, 1, 1));
}

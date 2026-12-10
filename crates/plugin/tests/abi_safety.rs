use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::c_void;

use oxitone_plugin::abi::{
    OxiHostContextV3, OxiParameterEventV3, OxiProcessContextV3, OxiStateViewV3, ABI_MAJOR,
    OXI_RESAMPLE_SINC256, OXI_RESET_FLUSH,
};
use oxitone_plugin::{
    ChannelLayout, HostContext, NoteEvent, NoteEventKind, ParamSpec, Plugin, PluginFault,
    PluginMeta, ProcessBlock, StaticPluginEntry,
};

thread_local! {
    static TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
    static FREES: Cell<usize> = const { Cell::new(0) };
}

struct Counting;
#[global_allocator]
static ALLOCATOR: Counting = Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = TRACKING.try_with(|active| {
            if active.get() {
                ALLOCS.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let _ = TRACKING.try_with(|active| {
            if active.get() {
                FREES.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn count_allocs(run: impl FnOnce()) -> (usize, usize) {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            TRACKING.with(|a| a.set(false));
        }
    }
    ALLOCS.with(|n| n.set(0));
    FREES.with(|n| n.set(0));
    TRACKING.with(|a| a.set(true));
    let _guard = Guard;
    run();
    (ALLOCS.with(Cell::get), FREES.with(Cell::get))
}

struct PanicOrGain {
    gain: f32,
    panic_next: bool,
    latency: u64,
}

const GAIN_PARAMS: [ParamSpec; 1] = [ParamSpec::new(c"gain", c"Gain", 0.0, 2.0, 1.0)];

impl Plugin for PanicOrGain {
    const META: PluginMeta = PluginMeta::effect(
        c"test.panic_gain",
        c"1.0.0",
        ChannelLayout::Stereo,
        ChannelLayout::Stereo,
    )
    .sidechain_input(true)
    .reports_tail(true)
    .params(&GAIN_PARAMS);

    fn create(host: HostContext<'_>) -> Option<Self> {
        if host.max_block_size == 13 {
            return None;
        }
        Some(Self {
            gain: 1.0,
            panic_next: false,
            latency: 4,
        })
    }

    fn prepare(&mut self, _sample_rate: f64, max_block_size: u32) -> Result<(), PluginFault> {
        if max_block_size == 13 {
            return Err(PluginFault);
        }
        Ok(())
    }

    fn process(&mut self, block: &mut ProcessBlock<'_>) -> Result<(), PluginFault> {
        for param in block.parameters {
            if param.parameter_index == 0 {
                if param.value < 0.0 {
                    self.panic_next = true;
                } else {
                    self.gain = param.value as f32;
                }
            }
        }
        if self.panic_next {
            panic!("boom inside process");
        }
        for ch in 0..2 {
            for i in 0..block.frames {
                let sc = block.sidechain.map_or(0.0, |s| s[ch][i]);
                block.outputs[ch][i] = block.inputs[ch][i] * self.gain + sc;
            }
        }
        Ok(())
    }

    fn reset(&mut self) {
        self.panic_next = false;
    }

    fn tail_frames(&self) -> u64 {
        32
    }

    fn latency_frames(&self) -> u64 {
        self.latency
    }
}

oxitone_plugin::declare_plugin_entry!(static TEST_ENTRY: PanicOrGain);

#[test]
fn process_reset_tail_and_latency_have_zero_heap_allocations() {
    let entry = PanicOrGain::static_entry().as_raw();
    assert_eq!(entry.abi_major, ABI_MAJOR);

    let host = OxiHostContextV3 {
        struct_size: std::mem::size_of::<OxiHostContextV3>() as u32,
        sample_rate: 48_000.0,
        max_block_size: 16,
        resample_quality: OXI_RESAMPLE_SINC256,
        state: OxiStateViewV3 {
            bytes: std::ptr::null(),
            len: 0,
            schema: std::ptr::null(),
        },
        resources: std::ptr::null(),
        resource_count: 0,
        initial_parameters: std::ptr::null(),
        initial_parameter_count: 0,
        callbacks: std::ptr::null(),
    };
    let inst = unsafe { entry.create.unwrap()(&host) };
    assert!(!inst.is_null());
    assert_eq!(unsafe { entry.prepare.unwrap()(inst, 48_000.0, 16) }, 0);

    let in_l = [1.0f32; 16];
    let in_r = [2.0f32; 16];
    let sc_l = [0.25f32; 16];
    let sc_r = [0.5f32; 16];
    let mut out_l = [0.0f32; 16];
    let mut out_r = [0.0f32; 16];
    let inputs = [in_l.as_ptr(), in_r.as_ptr()];
    let sidechain = [sc_l.as_ptr(), sc_r.as_ptr()];
    let outputs = [out_l.as_mut_ptr(), out_r.as_mut_ptr()];
    let params = [OxiParameterEventV3 {
        frame_offset: 0,
        parameter_index: 0,
        value: 0.5,
    }];
    let notes = [NoteEvent {
        frame_offset: 0,
        kind: NoteEventKind::NoteOn,
        pitch: 60,
        velocity: 0.8,
        event_token: 1,
    }];
    let ctx = OxiProcessContextV3 {
        struct_size: std::mem::size_of::<OxiProcessContextV3>() as u32,
        frames: 16,
        sample_rate: 48_000.0,
        inputs: inputs.as_ptr(),
        input_count: 2,
        outputs: outputs.as_ptr(),
        output_count: 2,
        notes: notes.as_ptr(),
        note_count: 1,
        parameters: params.as_ptr(),
        parameter_count: 1,
        sidechain: sidechain.as_ptr(),
        sidechain_count: 2,
        transport: std::ptr::null(),
    };

    let mut status = 0;
    let mut tail = 0;
    let mut latency = 0;
    let counts = count_allocs(|| {
        for _ in 0..32 {
            unsafe {
                status |= entry.process.unwrap()(inst, &ctx);
                tail = entry.tail_frames.unwrap()(inst);
                latency = entry.latency_frames.unwrap()(inst);
                entry.reset.unwrap()(inst, OXI_RESET_FLUSH);
            }
        }
    });
    assert_eq!(counts, (0, 0));
    assert_eq!(status, 0);
    assert_eq!(tail, 32);
    assert_eq!(latency, 4);
    assert!((out_l[0] - 0.75).abs() < 1e-6);
    assert!((out_r[0] - 1.5).abs() < 1e-6);

    unsafe { entry.dispose.unwrap()(inst) };
}

#[test]
fn trampolines_reject_bad_pointers_overlapping_outputs_and_catch_panics() {
    let entry = TEST_ENTRY.as_raw();
    let bad_host = OxiHostContextV3 {
        struct_size: std::mem::size_of::<OxiHostContextV3>() as u32,
        sample_rate: 48_000.0,
        max_block_size: 13,
        resample_quality: OXI_RESAMPLE_SINC256,
        state: OxiStateViewV3 {
            bytes: std::ptr::null(),
            len: 0,
            schema: std::ptr::null(),
        },
        resources: std::ptr::null(),
        resource_count: 0,
        initial_parameters: std::ptr::null(),
        initial_parameter_count: 0,
        callbacks: std::ptr::null(),
    };
    assert!(unsafe { entry.create.unwrap()(std::ptr::null()) }.is_null());
    assert!(unsafe { entry.create.unwrap()(&bad_host) }.is_null());

    let host = OxiHostContextV3 {
        struct_size: std::mem::size_of::<OxiHostContextV3>() as u32,
        sample_rate: 48_000.0,
        max_block_size: 8,
        resample_quality: OXI_RESAMPLE_SINC256,
        state: OxiStateViewV3 {
            bytes: std::ptr::null(),
            len: 0,
            schema: std::ptr::null(),
        },
        resources: std::ptr::null(),
        resource_count: 0,
        initial_parameters: std::ptr::null(),
        initial_parameter_count: 0,
        callbacks: std::ptr::null(),
    };
    let inst = unsafe { entry.create.unwrap()(&host) };
    assert!(!inst.is_null());
    assert_eq!(unsafe { entry.prepare.unwrap()(inst, 48_000.0, 13) }, 1);
    assert_eq!(unsafe { entry.prepare.unwrap()(inst, f64::NAN, 8) }, 1);
    assert_eq!(unsafe { entry.prepare.unwrap()(inst, 48_000.0, 8) }, 0);

    // Reject overlapping output channels before slicing `&mut [f32]`.
    let in_buf = [1.0f32; 8];
    let mut shared_out = [0.0f32; 8];
    let inputs = [in_buf.as_ptr(), in_buf.as_ptr()];
    let bad_outputs = [shared_out.as_mut_ptr(), shared_out.as_mut_ptr()];
    let overlap_ctx = OxiProcessContextV3 {
        struct_size: std::mem::size_of::<OxiProcessContextV3>() as u32,
        frames: 8,
        sample_rate: 48_000.0,
        inputs: inputs.as_ptr(),
        input_count: 2,
        outputs: bad_outputs.as_ptr(),
        output_count: 2,
        notes: std::ptr::null(),
        note_count: 0,
        parameters: std::ptr::null(),
        parameter_count: 0,
        sidechain: std::ptr::null(),
        sidechain_count: 0,
        transport: std::ptr::null(),
    };
    assert_eq!(unsafe { entry.process.unwrap()(inst, &overlap_ctx) }, 1);

    // Trigger a Rust panic inside `process`: caught cleanly at the C boundary.
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];
    let outputs = [out_l.as_mut_ptr(), out_r.as_mut_ptr()];
    let panic_param = [OxiParameterEventV3 {
        frame_offset: 0,
        parameter_index: 0,
        value: -1.0,
    }];
    let panic_ctx = OxiProcessContextV3 {
        struct_size: std::mem::size_of::<OxiProcessContextV3>() as u32,
        frames: 8,
        sample_rate: 48_000.0,
        inputs: inputs.as_ptr(),
        input_count: 2,
        outputs: outputs.as_ptr(),
        output_count: 2,
        notes: std::ptr::null(),
        note_count: 0,
        parameters: panic_param.as_ptr(),
        parameter_count: 1,
        sidechain: std::ptr::null(),
        sidechain_count: 0,
        transport: std::ptr::null(),
    };
    assert_eq!(unsafe { entry.process.unwrap()(inst, &panic_ctx) }, 1);
    unsafe { entry.reset.unwrap()(inst, OXI_RESET_FLUSH) };
    unsafe { entry.dispose.unwrap()(inst) };
    unsafe { entry.dispose.unwrap()(std::ptr::null_mut::<c_void>()) };
}

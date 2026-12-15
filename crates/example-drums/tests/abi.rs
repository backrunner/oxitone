#[path = "../../render/tests/common/allocations.rs"]
mod allocations;

use oxitone_example_drums::{oxitone_plugin_entry_v1, Machine};
use oxitone_plugin::abi::{
    OxiHostContextV1, OxiParameterEventV1, OxiProcessContextV1, OxiStateViewV1,
    OXI_RESAMPLE_SINC256, OXI_RESET_FLUSH,
};
use oxitone_plugin::{manifest_json_from_meta, NoteEvent, NoteEventKind, Plugin};

#[test]
fn abi_offsets_parameter_before_note_tail_and_no_heap_activity() {
    let entry = unsafe { &*oxitone_plugin_entry_v1() };
    let host = OxiHostContextV1 {
        struct_size: std::mem::size_of::<OxiHostContextV1>() as u32,
        sample_rate: 48_000.0,
        max_block_size: 128,
        resample_quality: OXI_RESAMPLE_SINC256,
        state: OxiStateViewV1 {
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
    let ptr = unsafe { entry.create.unwrap()(&host) };
    assert!(!ptr.is_null());
    assert_eq!(unsafe { entry.prepare.unwrap()(ptr, 48_000.0, 128) }, 0);

    let mut left = [0.0; 128];
    let mut right = [0.0; 128];
    let outputs = [left.as_mut_ptr(), right.as_mut_ptr()];
    let notes = [NoteEvent {
        frame_offset: 7,
        kind: NoteEventKind::NoteOn,
        pitch: 38,
        velocity: 0.8,
        event_token: 1,
    }];
    let parameters = [OxiParameterEventV1 {
        frame_offset: 7,
        parameter_index: 1,
        value: 2.0,
    }];
    let ctx = OxiProcessContextV1 {
        struct_size: std::mem::size_of::<OxiProcessContextV1>() as u32,
        frames: 128,
        sample_rate: 48_000.0,
        inputs: std::ptr::null(),
        input_count: 0,
        outputs: outputs.as_ptr(),
        output_count: 2,
        notes: notes.as_ptr(),
        note_count: 1,
        parameters: parameters.as_ptr(),
        parameter_count: 1,
        sidechain: std::ptr::null(),
        sidechain_count: 0,
        transport: std::ptr::null(),
    };
    let mut status = 0;
    let mut remaining = 0;
    let counts = allocations::count(|| {
        for _ in 0..100 {
            unsafe {
                entry.reset.unwrap()(ptr, OXI_RESET_FLUSH);
                status |= entry.process.unwrap()(ptr, &ctx);
                remaining = entry.tail_frames.unwrap()(ptr);
            }
        }
    });
    assert_eq!(counts, (0, 0));
    assert_eq!(status, 0);
    assert_eq!(remaining, 48_000 - 121);
    assert_eq!(left[..8], [0.0; 8]);
    assert!(left[8..].iter().any(|v| *v != 0.0));
    let first = left;
    unsafe {
        entry.reset.unwrap()(ptr, OXI_RESET_FLUSH);
        entry.process.unwrap()(ptr, &ctx);
    }
    assert_eq!(first, left);
    unsafe { entry.dispose.unwrap()(ptr) };
}

#[test]
fn manifest_matches_meta_json() {
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("../manifest.json")).unwrap();
    let generated: serde_json::Value =
        serde_json::from_str(&manifest_json_from_meta(&Machine::META).unwrap()).unwrap();
    assert_eq!(generated, expected);
}

#[test]
fn abi_advertises_and_applies_initial_parameters_in_create() {
    use oxitone_plugin::abi::{OxiInitialParamV1, OXI_INITIAL_PARAMS_IN_CREATE};

    let entry = unsafe { &*oxitone_plugin_entry_v1() };
    let desc = unsafe { &*entry.descriptor };
    assert_ne!(desc.capabilities & OXI_INITIAL_PARAMS_IN_CREATE, 0);

    let init = [OxiInitialParamV1 {
        parameter_index: 0,
        value: 0.0,
    }];
    let host = OxiHostContextV1 {
        struct_size: std::mem::size_of::<OxiHostContextV1>() as u32,
        sample_rate: 48_000.0,
        max_block_size: 64,
        resample_quality: OXI_RESAMPLE_SINC256,
        state: OxiStateViewV1 {
            bytes: std::ptr::null(),
            len: 0,
            schema: std::ptr::null(),
        },
        resources: std::ptr::null(),
        resource_count: 0,
        initial_parameters: init.as_ptr(),
        initial_parameter_count: init.len() as u32,
        callbacks: std::ptr::null(),
    };
    let ptr = unsafe { entry.create.unwrap()(&host) };
    assert!(!ptr.is_null());
    assert_eq!(unsafe { entry.prepare.unwrap()(ptr, 48_000.0, 64) }, 0);

    let mut left = [1.0_f32; 64];
    let mut right = [1.0_f32; 64];
    let outputs = [left.as_mut_ptr(), right.as_mut_ptr()];
    let notes = [NoteEvent {
        frame_offset: 0,
        kind: NoteEventKind::NoteOn,
        pitch: 36,
        velocity: 1.0,
        event_token: 1,
    }];
    let ctx = OxiProcessContextV1 {
        struct_size: std::mem::size_of::<OxiProcessContextV1>() as u32,
        frames: 64,
        sample_rate: 48_000.0,
        inputs: std::ptr::null(),
        input_count: 0,
        outputs: outputs.as_ptr(),
        output_count: 2,
        notes: notes.as_ptr(),
        note_count: 1,
        parameters: std::ptr::null(),
        parameter_count: 0,
        sidechain: std::ptr::null(),
        sidechain_count: 0,
        transport: std::ptr::null(),
    };
    assert_eq!(unsafe { entry.process.unwrap()(ptr, &ctx) }, 0);
    // Initial `volume = 0.0` snapped in `create` produces complete silence from sample 0.
    assert_eq!(left, [0.0; 64]);
    assert_eq!(right, [0.0; 64]);
    unsafe { entry.dispose.unwrap()(ptr) };
}

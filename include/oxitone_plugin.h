#ifndef OXITONE_PLUGIN_H
#define OXITONE_PLUGIN_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Oxitone Plugin ABI v3.0 (OXP 1.0), native alignment; no packing pragmas.
 * Strings are UTF-8/NUL. Metadata and function pointers remain valid until
 * library unload. All enums use uint32_t. A zero status means success.
 */
enum { OXI_ABI_MAJOR = 3, OXI_ABI_MINOR = 0 };
enum {
    OXI_MAX_PARAMS = 4096,
    OXI_MAX_STATIC_RESOURCES = 32,
    OXI_MAX_DYNAMIC_RESOURCES = 256
};
enum { OXI_INSTRUMENT = 0, OXI_EFFECT = 1 };
enum { OXI_NONE = 0, OXI_MONO = 1, OXI_STEREO = 2 };
enum {
    OXI_SIDECHAIN                = 1u << 0,
    OXI_REPORTS_TAIL             = 1u << 1,
    OXI_SUPPORTS_STATE           = 1u << 2,
    OXI_SUPPORTS_RESOURCES       = 1u << 3,
    OXI_CONFIG_MIGRATE           = 1u << 4,
    OXI_DYNAMIC_RESOURCES        = 1u << 5,
    OXI_AUDIO_PASSTHROUGH        = 1u << 6,
    OXI_AUDIO_TAP                = 1u << 7,
    OXI_UI_ONLY_PARAMS           = 1u << 8,
    OXI_TRANSPORT_AWARE          = 1u << 9,
    OXI_MIDI_IN                  = 1u << 10,
    OXI_MIDI_OUT                 = 1u << 11,
    OXI_PREFER_ISOLATION         = 1u << 12,
    OXI_INITIAL_PARAMS_IN_CREATE = 1u << 13
};
enum { OXI_NORMALIZED = 0, OXI_DB, OXI_HZ, OXI_SEMITONES,
       OXI_SECONDS, OXI_BEATS, OXI_ENUM };
enum { OXI_SMOOTH_NONE = 0, OXI_SMOOTH_LINEAR, OXI_SMOOTH_ONE_POLE };
enum { OXI_CONTROL_RATE = 0, OXI_AUDIO_RATE = 1 };
enum { OXI_MAP_DEFAULT = 0, OXI_MAP_LINEAR, OXI_MAP_LOG,
       OXI_MAP_BIPOLAR, OXI_MAP_ENUM };
enum { OXI_NOTE_ON = 0, OXI_NOTE_OFF = 1 };
enum { OXI_RESOURCE_SAMPLE_PCM = 0, OXI_RESOURCE_OPAQUE_BYTES = 1 };
enum { OXI_RESET_FLUSH = 0, OXI_RESET_SEEK = 1, OXI_RESET_LOOP = 2 };
enum { OXI_RESAMPLE_SINC64 = 0, OXI_RESAMPLE_SINC256 = 1, OXI_RESAMPLE_SINC512 = 2 };
enum {
    OXI_TRANSPORT_VALID          = 1u << 0,
    OXI_TRANSPORT_PLAYING        = 1u << 1,
    OXI_TRANSPORT_TEMPO_CONSTANT = 1u << 2,
    OXI_TRANSPORT_SEEKED         = 1u << 3,
    OXI_TRANSPORT_LOOP_ACTIVE    = 1u << 4,
    OXI_TRANSPORT_BEAT_LOCK      = 1u << 5
};

typedef struct {
    const char *id, *label;
    uint32_t unit;
    double min, max, default_value;
    uint32_t smoothing, rate;
    uint8_t automation;
    uint32_t mapping;
} OxiParamSpecV3;

typedef struct {
    const char *id;
    uint32_t kind;
    uint8_t required;
} OxiResourceSlotSpecV3;

typedef struct {
    uint32_t abi_major, abi_minor, struct_size;
    const char *plugin_id, *plugin_version;
    uint32_t kind, input_layout, output_layout, capabilities;
    const OxiParamSpecV3 *params;
    uint32_t param_count;
    const OxiResourceSlotSpecV3 *resources;
    uint32_t resource_count;
    const char *state_schema;
    uint32_t max_polyphony;
} OxiPluginDescriptorV3;

/* Immutable configuration state bytes (UTF-8 JSON for structured schemas or
 * immutable binary payload for opaque schemas). Valid only for the call.
 */
typedef struct {
    const uint8_t *bytes;
    uint64_t len;
    const char *schema;
} OxiStateViewV3;

/* Host-prepared immutable resource view passed to create or returned by
 * resolve_sample. The host retains backing storage leases until after dispose
 * returns; process may read borrowed pointers without locks or allocation.
 * musical_length_beats is NaN when unset. loop_start/loop_end give a half-open
 * frame loop region `[loop_start, loop_end)` when `loop_end > loop_start &&
 * loop_end <= frames`; `(0, 0)` means unlooped.
 */
typedef struct {
    const char *slot_id;
    uint32_t kind;
    uint32_t channels;
    uint64_t frames;
    double sample_rate;
    double source_sample_rate;
    double musical_length_beats;
    uint64_t loop_start;
    uint64_t loop_end;
    const float *const *pcm_channels;
    const uint8_t *bytes;
    uint64_t byte_len;
} OxiResourceViewV3;

typedef struct {
    uint32_t parameter_index;
    double value;
} OxiInitialParamV3;

/* Control-thread callbacks valid only during create. Never retain past create. */
typedef struct {
    uint32_t struct_size;
    const void *user_data;
    uint32_t (*resolve_sample)(const void *user_data, const char *sample_id, OxiResourceViewV3 *out_view);
    uint32_t (*beat_to_frame)(const void *user_data, double beat, uint64_t *out_frame);
    double (*bpm_at_frame)(const void *user_data, uint64_t frame);
    uint32_t (*tempo_range)(const void *user_data, double *out_min_bpm, double *out_max_bpm);
} OxiHostCallbacksV3;

typedef struct {
    uint32_t struct_size;
    double sample_rate;
    uint32_t max_block_size;
    uint32_t resample_quality;
    OxiStateViewV3 state;
    const OxiResourceViewV3 *resources;
    uint32_t resource_count;
    const OxiInitialParamV3 *initial_parameters;
    uint32_t initial_parameter_count;
    const OxiHostCallbacksV3 *callbacks;
} OxiHostContextV3;

typedef struct {
    const char *slot_id;
    const char *sample_id;
} OxiResourceBindingV3;

/* Control-thread configuration validation context. */
typedef struct {
    uint32_t struct_size;
    OxiStateViewV3 state;
    uint8_t has_state;
    const OxiInitialParamV3 *initial_parameters;
    uint32_t initial_parameter_count;
    const OxiResourceBindingV3 *resource_bindings;
    uint32_t resource_binding_count;
    const void *user_data;
    uint32_t (*sample_frames)(const void *user_data, const char *sample_id, uint64_t *out_frames);
} OxiValidateContextV3;

/* Realtime-safe per-block transport and tempo context (POD). */
typedef struct {
    uint32_t struct_size;
    uint32_t flags;
    uint64_t block_start_frame;
    double block_start_beat;
    double block_end_beat;
    double bpm;
    double sync_rate_beats;
} OxiTransportInfoV3;

/* event_token pairs overlapping same-pitch NoteOn/NoteOff voices within one
 * runtime session (0 = untokened). Never persisted or used in random seeds.
 */
typedef struct {
    uint32_t frame_offset, kind;
    uint8_t pitch;
    float velocity;
    uint64_t event_token;
} OxiNoteEventV3;

typedef struct {
    uint32_t frame_offset, parameter_index;
    double value;
} OxiParameterEventV3;

/* Pointers borrow host-owned buffers for this call only. Each channel has
 * frames samples; counts define valid table lengths, including zero.
 * Events are sorted by frame_offset (< frames), stable at equal offsets.
 * Parameter indices refer to descriptor order, values use physical units.
 * At a shared frame: note-off, parameter, note-on. No pointer may be kept.
 */
typedef struct {
    uint32_t struct_size;
    uint32_t frames;
    double sample_rate;
    const float *const *inputs;
    uint32_t input_count;
    float *const *outputs;
    uint32_t output_count;
    const OxiNoteEventV3 *notes;
    uint32_t note_count;
    const OxiParameterEventV3 *parameters;
    uint32_t parameter_count;
    const float *const *sidechain;
    uint32_t sidechain_count;
    const OxiTransportInfoV3 *transport;
} OxiProcessContextV3;

typedef struct {
    uint32_t abi_major, abi_minor, struct_size;
    const OxiPluginDescriptorV3 *descriptor;
    const char *min_host_version;
    void *(*create)(const OxiHostContextV3 *);
    void (*dispose)(void *);
    uint32_t (*prepare)(void *, double, uint32_t);
    uint32_t (*process)(void *, const OxiProcessContextV3 *);
    void (*reset)(void *, uint32_t reason);
    uint64_t (*tail_frames)(const void *);
    uint64_t (*latency_frames)(const void *);
    /* Optional hooks (NULL if unused). */
    uint32_t (*validate_config)(const OxiValidateContextV3 *ctx, char *err_buf, uint32_t err_cap);
    uint32_t (*migrate_config)(
        const char *from_version,
        const OxiStateViewV3 *state,
        uint8_t *out_buf,
        uint32_t out_cap,
        uint32_t *out_len
    );
    uint64_t (*sync_lookahead_frames)(const void *);
} OxiPluginEntryV3;

/* create/prepare/dispose/validate_config/migrate_config: control thread, may
 * allocate. create returns NULL on failure. process/reset/tail_frames/
 * latency_frames/sync_lookahead_frames: realtime-safe, no allocation/
 * deallocation, locks, blocking, I/O or unwinding. Instances may move between
 * threads; host serializes access to each instance. latency may change only
 * in prepare.
 */
const OxiPluginEntryV3 *oxitone_plugin_entry_v3(void);

#ifdef __cplusplus
}
#endif
#endif

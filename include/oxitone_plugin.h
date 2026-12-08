#ifndef OXITONE_PLUGIN_H
#define OXITONE_PLUGIN_H
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ABI v2.0, native alignment; no packing pragmas. Strings are UTF-8/NUL.
 * Metadata and function pointers remain valid until library unload.
 * All enums use uint32_t. A zero lifecycle status means success.
 */
enum { OXI_ABI_MAJOR = 2, OXI_ABI_MINOR = 0 };
enum { OXI_INSTRUMENT = 0, OXI_EFFECT = 1 };
enum { OXI_NONE = 0, OXI_MONO = 1, OXI_STEREO = 2 };
enum {
    OXI_SIDECHAIN = 1,
    OXI_REPORTS_TAIL = 2,
    OXI_SUPPORTS_STATE = 4,
    OXI_SUPPORTS_RESOURCES = 8,
    OXI_CONFIG_MIGRATE = 16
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

typedef struct {
    const char *id, *label;
    uint32_t unit;
    double min, max, default_value;
    uint32_t smoothing, rate;
    uint8_t automation;
    uint32_t mapping;
} OxiParamSpecV2;

typedef struct {
    const char *id;
    uint32_t kind;
    uint8_t required;
} OxiResourceSlotSpecV2;

typedef struct {
    uint32_t abi_major, abi_minor, struct_size;
    const char *plugin_id, *plugin_version;
    uint32_t kind, input_layout, output_layout, capabilities;
    const OxiParamSpecV2 *params;
    uint32_t param_count;
    const OxiResourceSlotSpecV2 *resources;
    uint32_t resource_count;
    const char *state_schema;
    uint32_t max_polyphony;
} OxiPluginDescriptorV2;

/* Immutable configuration state bytes (UTF-8 JSON for structured schemas or
 * immutable binary payload for opaque schemas). Valid only for the call.
 */
typedef struct {
    const uint8_t *bytes;
    uint64_t len;
    const char *schema;
} OxiStateViewV2;

/* Host-prepared immutable resource view passed to create. The host retains
 * backing storage leases (PCM buffers / opaque bytes) until after dispose
 * returns; process may read borrowed pointers without locks or allocation.
 */
typedef struct {
    const char *slot_id;
    uint32_t kind;
    uint32_t channels;
    uint64_t frames;
    double sample_rate;
    const float *const *pcm_channels;
    const uint8_t *bytes;
    uint64_t byte_len;
} OxiResourceViewV2;

typedef struct {
    uint32_t struct_size;
    double sample_rate;
    uint32_t max_block_size;
    OxiStateViewV2 state;
    const OxiResourceViewV2 *resources;
    uint32_t resource_count;
} OxiHostContextV2;

/* event_token pairs overlapping same-pitch NoteOn/NoteOff voices within one
 * runtime session (0 = untokened). Never persisted or used in random seeds.
 */
typedef struct {
    uint32_t frame_offset, kind;
    uint8_t pitch;
    float velocity;
    uint64_t event_token;
} OxiNoteEventV2;

typedef struct {
    uint32_t frame_offset, parameter_index;
    double value;
} OxiParameterEventV2;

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
    const OxiNoteEventV2 *notes;
    uint32_t note_count;
    const OxiParameterEventV2 *parameters;
    uint32_t parameter_count;
    const float *const *sidechain;
    uint32_t sidechain_count;
} OxiProcessContextV2;

typedef struct {
    uint32_t abi_major, abi_minor, struct_size;
    const OxiPluginDescriptorV2 *descriptor;
    const char *min_host_version;
    void *(*create)(const OxiHostContextV2 *);
    void (*dispose)(void *);
    uint32_t (*prepare)(void *, double, uint32_t);
    uint32_t (*process)(void *, const OxiProcessContextV2 *);
    void (*reset)(void *, uint32_t reason);
    uint64_t (*tail_frames)(const void *);
    uint64_t (*latency_frames)(const void *);
    /* Optional control-thread configuration hooks (NULL if unused). */
    uint32_t (*validate_config)(const OxiStateViewV2 *state, char *err_buf, uint32_t err_cap);
    uint32_t (*migrate_config)(
        const char *from_version,
        const OxiStateViewV2 *state,
        uint8_t *out_buf,
        uint32_t out_cap,
        uint32_t *out_len
    );
} OxiPluginEntryV2;

/* create/prepare/dispose/validate_config/migrate_config: control thread, may
 * allocate. create returns NULL on failure. process/reset/tail_frames/
 * latency_frames: realtime-safe, no allocation/deallocation, locks, blocking,
 * I/O or unwinding. Instances may move between threads; host serializes
 * access to each instance. latency may change only in prepare.
 */
const OxiPluginEntryV2 *oxitone_plugin_entry_v2(void);

#ifdef __cplusplus
}
#endif
#endif

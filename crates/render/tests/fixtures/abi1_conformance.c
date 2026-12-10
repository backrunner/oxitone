/* ABI 1.0 conformance fixture: state validation, config migration, prepared PCM
 * resource lease, event_token voice pairing, transport awareness, and reset reasons.
 */
#include "oxitone_plugin.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    int active;
    uint64_t token;
    uint64_t pos;
    float velocity;
} Voice;

typedef struct {
    float scale;
    const float *sample_l;
    uint64_t sample_frames;
    Voice voices[8];
    uint32_t last_reset_reason;
} SamplerV3;

static int parse_scale(const OxiStateViewV1 *state, float *out_scale) {
    *out_scale = 1.0f;
    if (!state || state->len == 0 || !state->bytes) return 0;
    char buf[256];
    if (state->len >= sizeof(buf)) return -1;
    memcpy(buf, state->bytes, (size_t)state->len);
    buf[state->len] = '\0';
    const char *p = strstr(buf, "\"scale\":");
    if (!p) return -1;
    double val = strtod(p + 8, NULL);
    if (val < 0.0 || val > 2.0) return -1;
    *out_scale = (float)val;
    return 0;
}

static uint32_t validate_config(
    const OxiValidateContextV1 *ctx,
    char *err_buf,
    uint32_t err_cap
) {
    if (!ctx || ctx->struct_size < sizeof(OxiValidateContextV1)) return 1;
    float scale = 1.0f;
    if (parse_scale(&ctx->state, &scale) != 0) {
        if (err_buf && err_cap > 0) {
            snprintf(err_buf, err_cap, "state.scale must be within 0..=2");
        }
        return 1;
    }
    return 0;
}

static uint32_t migrate_config(
    const char *from_version,
    const OxiStateViewV1 *state,
    uint8_t *out_buf,
    uint32_t out_cap,
    uint32_t *out_len
) {
    (void)from_version;
    float scale = 1.0f;
    if (parse_scale(state, &scale) != 0) return 1;
    char tmp[128];
    int n = snprintf(tmp, sizeof(tmp), "{\"scale\":%.3f,\"migrated\":true}", scale);
    if (n <= 0 || (uint32_t)n > out_cap) return 1;
    memcpy(out_buf, tmp, (size_t)n);
    *out_len = (uint32_t)n;
    return 0;
}

static void *create(const OxiHostContextV1 *host) {
    if (!host || host->struct_size < sizeof(OxiHostContextV1)) return NULL;
    float scale = 1.0f;
    if (parse_scale(&host->state, &scale) != 0) return NULL;
    const float *pcm_l = NULL;
    uint64_t frames = 0;
    for (uint32_t i = 0; i < host->resource_count; i++) {
        const OxiResourceViewV1 *r = &host->resources[i];
        if (r->slot_id && strcmp(r->slot_id, "sample") == 0
            && r->kind == OXI_RESOURCE_SAMPLE_PCM && r->channels >= 1 && r->pcm_channels) {
            pcm_l = r->pcm_channels[0];
            frames = r->frames;
        }
    }
    if (!pcm_l || frames == 0) return NULL;
    SamplerV3 *s = calloc(1, sizeof(SamplerV3));
    if (!s) return NULL;
    s->scale = scale;
    s->sample_l = pcm_l;
    s->sample_frames = frames;
    return s;
}

static void dispose(void *instance) { free(instance); }

static uint32_t prepare(void *instance, double rate, uint32_t block) {
    (void)instance;
    return rate > 0 && block > 0 ? 0 : 1;
}

static void reset(void *instance, uint32_t reason) {
    SamplerV3 *s = instance;
    s->last_reset_reason = reason;
    for (int i = 0; i < 8; i++) s->voices[i].active = 0;
}

static uint64_t tail(const void *instance) {
    const SamplerV3 *s = instance;
    uint64_t max_rem = 0;
    for (int i = 0; i < 8; i++) {
        if (s->voices[i].active && s->voices[i].pos < s->sample_frames) {
            uint64_t rem = s->sample_frames - s->voices[i].pos;
            if (rem > max_rem) max_rem = rem;
        }
    }
    return max_rem;
}

static uint64_t latency(const void *instance) {
    (void)instance;
    return 0;
}

static uint32_t process(void *instance, const OxiProcessContextV1 *ctx) {
    SamplerV3 *s = instance;
    uint32_t n = 0;
    for (uint32_t f = 0; f < ctx->frames; f++) {
        while (n < ctx->note_count && ctx->notes[n].frame_offset == f) {
            const OxiNoteEventV1 *ev = &ctx->notes[n++];
            if (ev->kind == OXI_NOTE_ON) {
                for (int i = 0; i < 8; i++) {
                    if (!s->voices[i].active) {
                        s->voices[i].active = 1;
                        s->voices[i].token = ev->event_token;
                        s->voices[i].pos = 0;
                        s->voices[i].velocity = ev->velocity;
                        break;
                    }
                }
            } else {
                for (int i = 0; i < 8; i++) {
                    if (s->voices[i].active && s->voices[i].token == ev->event_token) {
                        s->voices[i].active = 0;
                    }
                }
            }
        }
        float sum = 0.0f;
        for (int i = 0; i < 8; i++) {
            if (s->voices[i].active) {
                if (s->voices[i].pos < s->sample_frames) {
                    sum += s->sample_l[s->voices[i].pos++] * s->voices[i].velocity * s->scale;
                } else {
                    s->voices[i].active = 0;
                }
            }
        }
        ctx->outputs[0][f] = sum;
        ctx->outputs[1][f] = sum;
    }
    return 0;
}

static const OxiResourceSlotSpecV1 resources[] = {
    {"sample", OXI_RESOURCE_SAMPLE_PCM, 1}
};

static const OxiPluginDescriptorV1 descriptor = {
    1, 0, sizeof(OxiPluginDescriptorV1),
    "fixture.abi1_sampler", "1.0.0", OXI_INSTRUMENT,
    OXI_NONE, OXI_STEREO,
    OXI_REPORTS_TAIL | OXI_SUPPORTS_STATE | OXI_SUPPORTS_RESOURCES | OXI_CONFIG_MIGRATE,
    NULL, 0,
    resources, 1,
    "fixture.abi1_sampler.state@1",
    8
};

static const OxiPluginEntryV1 entry = {
    1, 0, sizeof(OxiPluginEntryV1), &descriptor, "0.1.0",
    create, dispose, prepare, process, reset, tail, latency,
    validate_config, migrate_config, NULL
};

const OxiPluginEntryV1 *oxitone_plugin_entry_v1(void) { return &entry; }

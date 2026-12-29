/* SPDX-License-Identifier: Apache-2.0
 * Demolab device ABI v1. All calls on one owner thread. No shared audio thread.
 * Copy up to DML_CAPACITY bytes into dml_input() then call load (binary bank)
 * or send (UTF-8 control JSON). Read that many bytes from dml_response(),
 * without a trailing NUL. The next control call replaces the reply.
 */
#ifndef DEMOLAB_H
#define DEMOLAB_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
#define DML_RATE 48000
#define DML_CAPACITY 65536
#define DML_MAX_BLOCK 4096
#define DML_VOICES 16
#define DML_MAX_EVENTS 1024
/* Additional dml_send controls in R009, on the control path only.
 * queue_batch takes events[] and returns stats. queue_auto takes frame,
 * asset, gain and pan and returns the resolved v1 event for recording. */
/* Offline compiler, independent of the cartridge. Copy one UTF-8 API
 * request into input(), run(length), then copy the returned count of JSON
 * response bytes and audio_len() audio bytes before another call to run().
 * Audio is a WAV for render/replay or consecutive WAVs for batch.
 * Never free these thread-local buffers. Keep synthesis off device callbacks. */
uint8_t *dml_agent_input(void);
size_t dml_agent_run(size_t length);
const uint8_t *dml_agent_response(void);
const uint8_t *dml_agent_audio(void);
size_t dml_agent_audio_len(void);

uint32_t dml_version(void);
uint8_t *dml_input(void);
size_t dml_load(size_t length);
size_t dml_send(size_t length);
const uint8_t *dml_response(void);
/* Interleaved stereo, two signed samples per frame. Consume before next pull.
 * NULL if unloaded or outside 1..DML_MAX_BLOCK. Never free returned pointers. */
const int16_t *dml_pull(size_t frames);
void dml_unload(void);
#ifdef __cplusplus
}
#endif
#endif

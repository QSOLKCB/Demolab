/* SPDX-License-Identifier: Apache-2.0
 * Minimal C99 host. Load a bank, queue a log and pull PCM in uneven blocks.
 */
#include "demolab.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static size_t read_bytes(const char *path, uint8_t *out, size_t cap) {
    FILE *f = fopen(path, "rb");
    assert(f);
    size_t count = fread(out, 1, cap, f);
    assert(count && !ferror(f) && fgetc(f) == EOF);
    fclose(f);
    return count;
}

static void check(size_t n, int ok) {
    const uint8_t *data = dml_response();
    const char *needle = ok ? "\"ok\":true" : "\"ok\":false";
    size_t length = strlen(needle);
    for (size_t i = 0; i + length <= n; ++i)
        if (!memcmp(data+i, needle, length)) return;
    fwrite(data, 1, n, stderr);
    assert(0);
}

int main(int argc, char **argv) {
    assert((argc == 3 || argc == 5) && dml_version() == 1);
    assert(!dml_pull(1));
    check(dml_load(read_bytes(argv[1], dml_input(), DML_CAPACITY)), 1);
#ifdef DML_TEST_RELAY
    /* Resolve a slot, reject a partially valid page and exercise a stop.
     * The following schedule will reset this short probe. */
    const char automatic[] = "{\"op\":\"queue_auto\",\"frame\":0,\"asset\":\"motor\",\"gain\":100,\"pan\":0}";
    const char broken[] = "{\"op\":\"queue_batch\",\"events\":[{\"frame\":0,\"command\":{\"op\":\"stop_all\"}},{\"frame\":0,\"command\":{\"op\":\"stop\",\"slot\":16}}]}";
    const char stop[] = "{\"op\":\"queue_batch\",\"events\":[{\"frame\":1,\"command\":{\"op\":\"stop\",\"slot\":0}}]}";
    memcpy(dml_input(), automatic, sizeof(automatic)-1);
    check(dml_send(sizeof(automatic)-1), 1);
    memcpy(dml_input(), broken, sizeof(broken)-1);
    check(dml_send(sizeof(broken)-1), 0);
    memcpy(dml_input(), stop, sizeof(stop)-1);
    check(dml_send(sizeof(stop)-1), 1);
    const int16_t *probe = dml_pull(2);
    assert(probe && (probe[0] || probe[1]) && !probe[2] && !probe[3]);
#endif
    const char prefix[] = "{\"op\":\"schedule\",\"log\":";
    uint8_t *input = dml_input();
    size_t n = sizeof(prefix)-1;
    memcpy(input, prefix, n);
    n += read_bytes(argv[2], input+n, DML_CAPACITY-n-1);
    input[n++] = '}';
    check(dml_send(n), 1);
    /* A broken replacement and invalid pull must not disturb playback. */
    check(dml_load(12), 0);
    check(dml_send(DML_CAPACITY+1), 0);
    assert(!dml_pull(0) && !dml_pull(DML_MAX_BLOCK+1));
    size_t remaining = argc == 5 ? strtoul(argv[3], NULL, 10) : 614400;
    size_t block = argc == 5 ? strtoul(argv[4], NULL, 10) : 317;
    assert(block && block <= DML_MAX_BLOCK);
    while (remaining) {
        size_t frames = remaining < block ? remaining : block;
        const int16_t *pcm = dml_pull(frames);
        assert(pcm && fwrite(pcm, sizeof(*pcm)*2, frames, stdout) == frames);
        remaining -= frames;
    }
    dml_unload();
    assert(!dml_pull(1));
    return 0;
}

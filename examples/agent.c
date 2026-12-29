/* SPDX-License-Identifier: Apache-2.0
 * Read one UTF-8 API request. Write its JSON response to stderr and binary
 * audio (if any) to stdout. Inspect the envelope before using the audio. */
#include "demolab.h"
#include <stdio.h>

int main(void) {
    size_t n = fread(dml_agent_input(), 1, DML_CAPACITY, stdin);
    if (getchar() != EOF) n = DML_CAPACITY + 1;
    if (ferror(stdin)) return 1;
    size_t result = dml_agent_run(n);
    if (fwrite(dml_agent_response(), 1, result, stderr) != result ||
        fputc('\n', stderr) == EOF) return 1;
    size_t audio = dml_agent_audio_len();
    if (audio && fwrite(dml_agent_audio(), 1, audio, stdout) != audio) return 1;
    return fflush(stdout) != 0 || fflush(stderr) != 0;
}

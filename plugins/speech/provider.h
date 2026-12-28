#pragma once

// Providers expose a contiguous list of installed voices and render one
// bounded UTF-8 phrase to a private WAV. Calls belong to a serial worker.
typedef struct {
    const char *name;
    const char *(*voice)(const char *directory, int index);
    // Returns the next byte offset, zero at paragraph end, or -1 on error.
    int (*render)(const char *directory, int index, float speed,
                  const char *paragraph, int offset, const char *output);
    void (*release)(void);
} AMSpeechProvider;

extern const AMSpeechProvider AMKokoro;

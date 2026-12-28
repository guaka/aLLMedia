#include "provider.h"
#include "sherpa.h"
#include <limits.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

typedef struct { const char *label, *language; int speaker; } Voice;
static const Voice voices[] = {
    {"English US · Heart", "en-us", 3},
    {"English UK · Emma", "en", 21},
    {"Italiano · Sara", "it", 35},
    {"Português BR · Dora", "pt-br", 42},
    {"Español · Dora", "es", 28},
    {"Français · Siwis", "fr", 30},
    {"Português PT · Logus", "pt", 0},
};
static const SherpaOnnxOfflineTts *engine;
static int selected = -1;
static char current[PATH_MAX];

static int file(char *out, const char *folder, const char *name) {
    int n = snprintf(out, PATH_MAX, "%s/%s", folder, name);
    return n > 0 && n < PATH_MAX && access(out, R_OK) == 0;
}

static int portugal(int index) { return !strcmp(voices[index].language, "pt"); }

static const char *voice(const char *dir, int index) {
    char path[PATH_MAX];
    if (index < 0 || (size_t)index >= sizeof voices / sizeof *voices) return NULL;
    if (!file(path, dir, portugal(index) ? "pt/pt.onnx" : "model.int8.onnx")) return NULL;
    return voices[index].label;
}

static void release(void) {
    if (engine) SherpaOnnxDestroyOfflineTts(engine);
    engine = NULL;
    selected = -1;
}

static int load(const char *dir, int index) {
    if (!voice(dir, index)) return 0;
    if (engine && index == selected && !strcmp(current, dir)) return 1;
    release();
    char model[PATH_MAX], table[PATH_MAX], tokens[PATH_MAX], data[PATH_MAX];
    if (!file(model, dir, portugal(index) ? "pt/pt.onnx" : "model.int8.onnx") ||
        !file(table, dir, portugal(index) ? "pt/pt.bin" : "voices.bin") ||
        !file(tokens, dir, "tokens.txt") || !file(data, dir, "espeak-ng-data/phondata")) return 0;
    *strrchr(data, '/') = 0;
    SherpaOnnxOfflineTtsConfig config = {0};
    config.model.num_threads = 2;
    config.model.provider = "cpu";
    config.max_num_sentences = 1;
    config.model.kokoro = (SherpaOnnxOfflineTtsKokoroModelConfig){
        .model = model, .voices = table, .tokens = tokens,
        .data_dir = data, .lang = voices[index].language, .length_scale = 1
    };
    engine = SherpaOnnxCreateOfflineTts(&config);
    if (!engine) return 0;
    selected = index;
    strcpy(current, dir);
    return 1;
}

// Stop at punctuation or the last word boundary. Never split a UTF-8 scalar.
static int phrase(const char *s, int limit) {
    int i = 0, space = 0;
    while (s[i] && i < limit) {
        if (s[i] == ' ' || s[i] == '\n') space = i + 1;
        if (i > 12 && strchr(".!?", s[i]) && s[i+1] == ' ') return i + 1;
        ++i;
    }
    if (s[i] && space) return space;
    while ((s[i] & 0xc0) == 0x80) --i;
    return i;
}

static int render(const char *dir, int index, float speed, const char *text, int offset, const char *out) {
    if (offset < 0 || (size_t)offset >= strlen(text) || !(speed >= .5f && speed <= 2.f) ||
        !load(dir, index)) return -1;
    const char *start = text + offset;
    int count = phrase(start, offset ? 140 : 70);
    if (!count) return -1;
    char input[141];
    memcpy(input, start, count);
    input[count] = 0;
    SherpaOnnxGenerationConfig cfg = {.speed = speed, .sid = voices[index].speaker, .silence_scale = 1};
    const SherpaOnnxGeneratedAudio *audio =
        SherpaOnnxOfflineTtsGenerateWithConfig(engine, input, &cfg, NULL, NULL);
    if (!audio) return -1;
    int ok = audio->n > 0 && SherpaOnnxWriteWave(audio->samples, audio->n, audio->sample_rate, out);
    SherpaOnnxDestroyOfflineTtsGeneratedAudio(audio);
    if (!ok) return -1;
    while (start[count] && strchr(" \r\n\t", start[count])) ++count;
    return start[count] ? offset + count : 0;
}

const AMSpeechProvider AMKokoro = {"Kokoro", voice, render, release};

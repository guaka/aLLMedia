#include "assistant.h"
#ifdef __APPLE__
#include <llama/llama.h>
#else
#include <llama.h>
#endif
#include <pthread.h>
#include <stdlib.h>
#include <string.h>

static pthread_once_t once = PTHREAD_ONCE_INIT;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

char *am_answer(const char *path, const char *prompt) {
    if (!path || !prompt || strlen(prompt) > 4000) return NULL;
    pthread_mutex_lock(&lock);
    pthread_once(&once, llama_backend_init);
    struct llama_model_params params = llama_model_default_params();
    params.n_gpu_layers = 0;
    struct llama_model *model = llama_model_load_from_file(path, params);
    struct llama_context *ctx = NULL;
    struct llama_sampler *sampler = NULL;
    char *result = NULL;
    if (!model) goto done;
    const struct llama_vocab *vocab = llama_model_get_vocab(model);
    llama_token tokens[896];
    int n = llama_tokenize(vocab, prompt, strlen(prompt), tokens, 896, false, true);
    if (n <= 0) goto done;
    struct llama_context_params options = llama_context_default_params();
    options.n_ctx = options.n_batch = 1024;
    options.n_threads = options.n_threads_batch = 3;
    ctx = llama_init_from_model(model, options);
    if (!ctx) goto done;
    sampler = llama_sampler_init_greedy();
    if (!sampler) goto done;
    char output[4096] = {0};
    int used = 0;
    for (int step = 0; step < 120; step++) {
        if (llama_decode(ctx, llama_batch_get_one(tokens, n)) != 0) goto done;
        tokens[0] = llama_sampler_sample(sampler, ctx, -1);
        n = 1;
        if (llama_vocab_is_eog(vocab, tokens[0])) break;
        int len = llama_token_to_piece(vocab, tokens[0], output + used, sizeof(output)-used-1, 0, false);
        if (len < 0) goto done;
        used += len;
    }
    if (used && !strstr(output, "<think>") && !strstr(output, "<|")) result = strdup(output);
done:
    if (sampler) llama_sampler_free(sampler);
    if (ctx) llama_free(ctx);
    if (model) llama_model_free(model);
    pthread_mutex_unlock(&lock);
    return result;
}

#ifdef __ANDROID__
#include <jni.h>
JNIEXPORT jbyteArray JNICALL Java_org_allmedia_mobile_LocalModel_answer(
    JNIEnv *env, jobject self, jstring path, jbyteArray prompt) {
    int size = (*env)->GetArrayLength(env, prompt);
    if (size > 4000) return NULL;
    char text[4001] = {0};
    (*env)->GetByteArrayRegion(env, prompt, 0, size, (jbyte *)text);
    const char *file = (*env)->GetStringUTFChars(env, path, NULL);
    if (!file) return NULL;
    char *answer = am_answer(file, text);
    (*env)->ReleaseStringUTFChars(env, path, file);
    if (!answer) return NULL;
    int length = strlen(answer);
    jbyteArray reply = (*env)->NewByteArray(env, length);
    if (reply) (*env)->SetByteArrayRegion(env, reply, 0, length, (jbyte *)answer);
    free(answer);
    return reply;
}
#endif

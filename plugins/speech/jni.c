#include "provider.h"
#include <jni.h>
#include <stdlib.h>

#define METHOD(x) Java_org_allmedia_mobile_Kokoro_##x

JNIEXPORT jstring JNICALL METHOD(label)(JNIEnv *env, jobject self, jstring root, jint index) {
    const char *dir = (*env)->GetStringUTFChars(env, root, NULL);
    if (!dir) return NULL;
    const char *label = AMKokoro.voice(dir, index);
    (*env)->ReleaseStringUTFChars(env, root, dir);
    return label ? (*env)->NewStringUTF(env, label) : NULL;
}

JNIEXPORT jint JNICALL METHOD(render)(JNIEnv *env, jobject self, jstring root, jint index,
                                     jfloat rate, jbyteArray text, jint offset, jstring output) {
    // Kotlin sends real UTF-8 rather than JNI modified UTF-8 for book text.
    int size = (*env)->GetArrayLength(env, text);
    char *bytes = calloc((size_t)size + 1, 1);
    if (!bytes) return -1;
    (*env)->GetByteArrayRegion(env, text, 0, size, (jbyte *)bytes);
    const char *dir = (*env)->GetStringUTFChars(env, root, NULL);
    const char *path = (*env)->GetStringUTFChars(env, output, NULL);
    int result = dir && path ? AMKokoro.render(dir, index, rate, bytes, offset, path) : -1;
    if (path) (*env)->ReleaseStringUTFChars(env, output, path);
    if (dir) (*env)->ReleaseStringUTFChars(env, root, dir);
    free(bytes);
    return result;
}

JNIEXPORT void JNICALL METHOD(release)(JNIEnv *env, jobject self) {
    AMKokoro.release();
}

char * _Nonnull am_request(const char * _Nonnull op, const char * _Nonnull value,
                          const char * _Nonnull query);
void am_free(char * _Nonnull result);
#ifdef AM_KOKORO
#import "../../../plugins/speech/Narrator.h"
#endif
#ifdef AM_ASSISTANT
#include "../../../plugins/assistant/assistant.h"
#endif

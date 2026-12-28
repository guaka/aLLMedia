#pragma once
// Caller owns the UTF-8 reply. NULL means the model could not answer.
char *am_answer(const char *model_path, const char *prompt);

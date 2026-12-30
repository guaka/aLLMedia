// Minimal stdin/stdout contract for the sandboxed fixture binary.
#include <stdio.h>
#include <string.h>

int main(void) {
    char prompt[8192];
    size_t size = fread(prompt, 1, sizeof(prompt)-1, stdin);
    prompt[size] = '\0';
    if (strstr(prompt, "failed-run")) return 1;
    if (strstr(prompt, "long-output")) {
        for (int i=0; i<1025; ++i) putchar('x');
    } else if (strstr(prompt, "hidden-output")) puts("<think>internal");
    else if (strstr(prompt, "Question:")) puts("Fixture reply [end of text]");
    else if (strstr(prompt, "Find the movie Dune")) puts("{\"kind\":\"movie\",\"title\":\"Dune\"}");
    else if (strstr(prompt, "Find the book Frankenstein")) puts("{\"kind\":\"book\",\"title\":\"Frankenstein\"}");
    else if (strstr(prompt, "user\nFind the series Dark")) puts("{\"kind\":\"series\",\"title\":\"Dark\"}");
    else puts("{\"kind\":\"music\",\"title\":\"Blue\"}");
    return 0;
}

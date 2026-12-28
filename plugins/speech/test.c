#include "provider.h"
#include <assert.h>
#include <stdio.h>

int main(int argc, char **argv) {
    assert(argc == 2);
    const char *texts[] = {
        "Welcome to your library. Let us read the next chapter.",
        "The sky was clear and the sun was shining.",
        "Buongiorno, oggi leggiamo un libro insieme.",
        "Bom dia, vamos ler um livro juntos.",
        "Buenos días, vamos a leer un libro.",
        "Bonjour, nous allons lire un livre ensemble.",
        "Bom dia, vamos ler um livro juntos."
    };
    for (int i = 0; i < 7; ++i) {
        const char *name = AMKokoro.voice(argv[1], i);
        assert(name);
        char path[32];
        snprintf(path, sizeof path, "speech-%d.wav", i);
        int next = AMKokoro.render(argv[1], i, 1, texts[i], 0, path);
        assert(next >= 0);
        if (!i) {
            assert(next > 0);
            assert(AMKokoro.render(argv[1], i, 1.2, texts[i], next, "next.wav") == 0);
        }
        printf("PASS %s\n", name);
    }
    assert(!AMKokoro.voice(argv[1], 7));
    AMKokoro.release();
}

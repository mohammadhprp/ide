// macOS provides an atomic exchange even for nonempty app directories.
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 3) return EXIT_FAILURE;
    if (renamex_np(argv[1], argv[2], RENAME_SWAP) != 0) {
        perror("Cannot exchange app bundles");
        return EXIT_FAILURE;
    }
    return EXIT_SUCCESS;
}

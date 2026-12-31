#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif

static int sibling_zig_from_path(const char *exe_path, char *out, size_t cap) {
    if (exe_path == NULL) {
        return -1;
    }
    const char *slash = strrchr(exe_path, '/');
    if (slash == NULL) {
        return -1;
    }
    size_t dir_len = (size_t)(slash - exe_path);
    if (dir_len == 0) {
        dir_len = 1;
    }
    if (dir_len + 5 > cap) {
        return -1;
    }
    memcpy(out, exe_path, dir_len);
    if (dir_len == 1 && out[0] == '/') {
        memcpy(out + 1, "zig", 4);
    } else {
        memcpy(out + dir_len, "/zig", 5);
    }
    return access(out, X_OK) == 0 ? 0 : -1;
}

static int locate_sibling_zig(const char *argv0, char *out, size_t cap) {
    if (sibling_zig_from_path(argv0, out, cap) == 0) {
        return 0;
    }
    char self_buf[PATH_MAX];
#ifdef __APPLE__
    uint32_t len = (uint32_t)sizeof(self_buf);
    if (_NSGetExecutablePath(self_buf, &len) == 0 && sibling_zig_from_path(self_buf, out, cap) == 0) {
        return 0;
    }
#else
    ssize_t n = readlink("/proc/self/exe", self_buf, sizeof(self_buf) - 1);
    if (n > 0) {
        self_buf[n] = '\0';
        if (sibling_zig_from_path(self_buf, out, cap) == 0) {
            return 0;
        }
    }
#endif
    return -1;
}

int main(int argc, char **argv) {
    char zig_path[PATH_MAX];
    if (locate_sibling_zig(argc > 0 ? argv[0] : NULL, zig_path, sizeof(zig_path)) != 0) {
        fprintf(stderr, "wasm-ld: failed to locate sibling zig executable\n");
        return 127;
    }
    char **exec_argv = (char **)calloc((size_t)argc + 2, sizeof(char *));
    if (exec_argv == NULL) {
        fprintf(stderr, "wasm-ld: out of memory\n");
        return 127;
    }
    exec_argv[0] = zig_path;
    exec_argv[1] = "wasm-ld";
    for (int i = 1; i < argc; i++) {
        exec_argv[i + 1] = argv[i];
    }
    exec_argv[argc + 1] = NULL;
    execv(zig_path, exec_argv);
    fprintf(stderr, "wasm-ld: execv(%s) failed: %s\n", zig_path, strerror(errno));
    return 127;
}

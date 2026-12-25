/* A stand-in for a head unit's interface: links against the vendor driver names, draws a few
 * tiles and reacts to touches. It is C on purpose, to test the ABI that real software uses.
 *
 *   dashboard          draw, then redraw on every tap until killed
 *   dashboard --unit   the same without a window, after a word on the IPC device
 *   dashboard --check  draw once, compare what OpenGL says was drawn, and exit
 */
#define _GNU_SOURCE
#include <EGL/egl.h>
#include <GLES3/gl3.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#define TILES 4
#define CHECK(ok, ...) \
    do { if (!(ok)) { fprintf(stderr, "dashboard:%d: ", __LINE__); fprintf(stderr, __VA_ARGS__); \
                      fputc('\n', stderr); exit(1); } } while (0)

static EGLDisplay display;
static EGLSurface surface;
static EGLContext context;
static int width, height;
static GLint colour, textured, use_texture;
static GLuint quad, indices, texture;

static GLuint compile(GLenum type, const char *source) {
    /* Two pieces, the second with an explicit length, like many engines do. */
    const char *parts[2] = {"precision mediump float;\n", source};
    GLint lengths[2] = {-1, (GLint)strlen(source)}, ok = 0;
    char log[512] = "";
    GLuint shader = glCreateShader(type);
    glShaderSource(shader, 2, parts, lengths);
    glCompileShader(shader);
    glGetShaderiv(shader, GL_COMPILE_STATUS, &ok);
    glGetShaderInfoLog(shader, sizeof log, NULL, log);
    CHECK(ok, "shader: %s", log);
    return shader;
}

static void setup(void) {
    GLuint program = glCreateProgram();
    GLint ok = 0;
    glAttachShader(program, compile(GL_VERTEX_SHADER,
        "attribute vec2 at; attribute vec2 uv; varying vec2 v;"
        "void main() { v = uv; gl_Position = vec4(at, 0.0, 1.0); }"));
    glAttachShader(program, compile(GL_FRAGMENT_SHADER,
        "uniform vec4 colour; uniform float use_texture; uniform sampler2D textured; varying vec2 v;"
        "void main() { gl_FragColor = mix(colour, texture2D(textured, v), use_texture); }"));
    glBindAttribLocation(program, 0, "at");
    glBindAttribLocation(program, 1, "uv");
    glLinkProgram(program);
    glGetProgramiv(program, GL_LINK_STATUS, &ok);
    CHECK(ok, "program does not link");
    glUseProgram(program);
    colour = glGetUniformLocation(program, "colour");
    textured = glGetUniformLocation(program, "textured");
    use_texture = glGetUniformLocation(program, "use_texture");
    CHECK(colour >= 0 && textured >= 0 && use_texture >= 0, "uniforms not found");

    /* Position and texture coordinates of the badge in the top right corner. */
    static const float vertices[] = {.80f, .60f, 0, 1,  .95f, .60f, 1, 1,  .95f, .90f, 1, 0,  .80f, .90f, 0, 0};
    static const uint16_t order[] = {0, 1, 2, 0, 2, 3};
    glGenBuffers(1, &quad);
    glBindBuffer(GL_ARRAY_BUFFER, quad);
    glBufferData(GL_ARRAY_BUFFER, sizeof vertices, NULL, GL_STATIC_DRAW);
    void *map = glMapBufferRange(GL_ARRAY_BUFFER, 0, sizeof vertices, GL_MAP_WRITE_BIT | GL_MAP_INVALIDATE_BUFFER_BIT);
    CHECK(map, "cannot map a buffer");
    memcpy(map, vertices, sizeof vertices);
    CHECK(glUnmapBuffer(GL_ARRAY_BUFFER), "unmap failed");
    glGenBuffers(1, &indices);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, indices);
    glBufferData(GL_ELEMENT_ARRAY_BUFFER, sizeof order, order, GL_STATIC_DRAW);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
    glBindBuffer(GL_ARRAY_BUFFER, 0);

    /* 3 RGB pixels per row: 9 bytes, padded to 12 by the default alignment. */
    static const uint8_t pixels[2][12] = {{255, 0, 0, 0, 255, 0, 0, 0, 255}, {255, 255, 0, 0, 255, 255, 255, 0, 255}};
    glGenTextures(1, &texture);
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGB, 3, 2, 0, GL_RGB, GL_UNSIGNED_BYTE, pixels);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glUniform1i(textured, 0);
}

static void draw(int selected) {
    glViewport(0, 0, width, height);
    glClearColor(.04f, .05f, .09f, 1);
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    glEnableVertexAttribArray(0);

    /* Tiles from application memory. */
    glUniform1f(use_texture, 0);
    for (int i = 0; i < TILES; i++) {
        float x = -.95f + i * 1.9f / TILES, w = 1.9f / TILES - .05f;
        float tile[] = {x, -.6f, x + w, -.6f, x, .4f, x + w, .4f};
        static const float idle[4] = {.13f, .16f, .24f, 1}, active[4] = {0, .4f, 1, 1};
        glUniform4fv(colour, 1, i == selected ? active : idle);
        glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, tile);
        glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    }

    /* Textured badge from buffer objects. */
    glUniform1f(use_texture, 1);
    glBindBuffer(GL_ARRAY_BUFFER, quad);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, indices);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 16, (void *)0);
    glVertexAttribPointer(1, 2, GL_FLOAT, GL_FALSE, 16, (void *)8);
    glEnableVertexAttribArray(1);
    glDrawElements(GL_TRIANGLES, 6, GL_UNSIGNED_SHORT, (void *)0);
    glDisableVertexAttribArray(1);
    glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0);
    glBindBuffer(GL_ARRAY_BUFFER, 0);
}

/* x and y from 0 to 1, from the top left corner. */
static void expect(const char *what, float x, float y, int r, int g, int b) {
    uint8_t p[4] = {0};
    glReadPixels(x * width, (1 - y) * height, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, p);
    CHECK(abs(p[0] - r) < 3 && abs(p[1] - g) < 3 && abs(p[2] - b) < 3,
          "%s is %d,%d,%d instead of %d,%d,%d", what, p[0], p[1], p[2], r, g, b);
}

static void *other_thread(void *shared) {
    /* A second context on a second thread, sharing objects: how loaders upload textures. */
    static const EGLint size[] = {EGL_WIDTH, 16, EGL_HEIGHT, 16, EGL_NONE};
    EGLConfig config = shared;
    EGLSurface scratch = eglCreatePbufferSurface(display, config, size);
    EGLContext loader = eglCreateContext(display, config, context, NULL);
    CHECK(eglMakeCurrent(display, scratch, scratch, loader), "second context");
    CHECK(glIsTexture(texture), "objects are not shared between contexts");
    CHECK(eglReleaseThread(), "release");
    CHECK(eglDestroyContext(display, loader) && eglDestroySurface(display, scratch), "cleanup");
    return NULL;
}

static void check(EGLConfig config) {
    expect("background", .5f, .95f, 10, 13, 23);
    expect("selected tile", .1f, .5f, 0, 102, 255);
    expect("idle tile", .4f, .5f, 33, 41, 61);
    expect("badge, first texel", .91f, .08f, 255, 0, 0);
    expect("badge, last texel", .965f, .17f, 255, 0, 255);

    /* Rows are 2 pixels apart but 1 pixel wide: the gap belongs to the application. */
    uint8_t rows[2][8];
    memset(rows, 0xAA, sizeof rows);
    glPixelStorei(GL_PACK_ROW_LENGTH, 2);
    glReadPixels(0, 0, 1, 2, GL_RGBA, GL_UNSIGNED_BYTE, rows);
    glPixelStorei(GL_PACK_ROW_LENGTH, 0);
    CHECK(rows[0][3] == 255 && rows[1][3] == 255, "rows were not read");
    CHECK(rows[0][4] == 0xAA && rows[1][7] == 0xAA, "the gap between rows was overwritten");

    GLint viewport[4] = {0}, units = 0;
    glGetIntegerv(GL_VIEWPORT, viewport);
    glGetIntegerv(GL_MAX_TEXTURE_IMAGE_UNITS, &units);
    CHECK(viewport[2] == width && viewport[3] == height && units >= 8, "state queries");
    CHECK(strstr((const char *)glGetString(GL_VERSION), "OpenGL ES 3"), "version string");
    void (*clear)(GLbitfield) = (void (*)(GLbitfield))eglGetProcAddress("glClear");
    CHECK(clear == glClear, "eglGetProcAddress");
    CHECK(glGetError() == GL_NO_ERROR, "drawing left an OpenGL error");
    glEnable(0xBAD);
    CHECK(glGetError() == GL_INVALID_ENUM, "errors are not reported");

    pthread_t thread;
    CHECK(!pthread_create(&thread, NULL, other_thread, config), "thread");
    pthread_join(thread, NULL);
}

static int32_t next_tap(int input) { /* returns x, or -1 when the lab is gone */
    struct __attribute__((packed)) { uint16_t op; uint32_t len; uint8_t kind; int32_t a, b, c; } e;
    while (recv(input, &e, sizeof e, MSG_WAITALL) == sizeof e)
        if (e.kind == 0 && e.c == 0) return e.a;
    return -1;
}

/* What a unit's program expects from its system, besides drawing. */
static void check_unit(void) {
    int device = open("/dev/csr", O_RDWR | O_CLOEXEC);
    CHECK(device >= 0, "no IPC device");
    CHECK(write(device, "\x01\x02\x03", 3) == 3, "IPC write");
    CHECK(ioctl(device, 0x1234, 0) < 0 && errno == ENOTTY, "an unknown ioctl must fail");
    CHECK(sysconf(_SC_NPROCESSORS_ONLN) == 4, "%ld CPUs", sysconf(_SC_NPROCESSORS_ONLN));
    CHECK(open("/etc/hul-test", O_WRONLY | O_CREAT, 0600) < 0 && errno == EROFS, "the system is writable");
    int data = open("/data/hul-test", O_WRONLY | O_CREAT, 0600);
    CHECK(data >= 0 && !close(data), "/data is not writable");
}

int main(int argc, char **argv) {
    static const EGLint want[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_RED_SIZE, 8, EGL_DEPTH_SIZE, 16, EGL_NONE};
    static const EGLint version[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
    EGLConfig config;
    EGLint n = 0;
    int unit = argc > 1 && !strcmp(argv[1], "--unit");
    if (unit) check_unit();
    display = eglGetDisplay(EGL_DEFAULT_DISPLAY);
    CHECK(eglInitialize(display, NULL, NULL), "eglInitialize");
    CHECK(eglChooseConfig(display, want, &config, 1, &n) && n == 1, "eglChooseConfig");
    context = eglCreateContext(display, config, EGL_NO_CONTEXT, version);
    static const EGLint size[] = {EGL_WIDTH, 1560, EGL_HEIGHT, 700, EGL_NONE};
    surface = unit ? eglCreatePbufferSurface(display, config, size)
                   : eglCreateWindowSurface(display, config, (EGLNativeWindowType)0, NULL);
    CHECK(eglMakeCurrent(display, surface, surface, context), "eglMakeCurrent");
    CHECK(eglQuerySurface(display, surface, EGL_WIDTH, &width), "width");
    CHECK(eglQuerySurface(display, surface, EGL_HEIGHT, &height), "height");
    setup();

    int selected = 0;
    draw(selected);
    if (argc > 1 && !strcmp(argv[1], "--check")) {
        check(config);
        CHECK(eglSwapBuffers(display, surface), "eglSwapBuffers");
        printf("dashboard: %dx%d, all checks passed\n", width, height);
        return 0;
    }
    int input = socket(AF_UNIX, SOCK_STREAM, 0);
    struct sockaddr_un at = {.sun_family = AF_UNIX, .sun_path = "/run/hul/input.sock"};
    CHECK(!connect(input, (struct sockaddr *)&at, sizeof at), "no input socket");
    for (int32_t x = 0; x >= 0; x = next_tap(input)) {
        selected = x * TILES / width;
        draw(selected);
        CHECK(eglSwapBuffers(display, surface), "eglSwapBuffers");
    }
    return 0;
}

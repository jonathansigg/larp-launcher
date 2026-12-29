/* A window with a WebView2 page, for a Blood program. Blood refuses header folders outside the
 * package, so the few Windows and WebView2 declarations it needs are written out here. The slots
 * of the WebView2 interfaces are checked against Microsoft's order at compile time (IDL order,
 * WebView2.h). Only for the spike: one window, one page, no error is recovered from. */
#include <stddef.h>
#include <stdint.h>

void *calloc(size_t, size_t);
void free(void *);

typedef int32_t HRESULT, BOOL;
/* wchar_t comes from stddef.h: 16 bits on Windows */
typedef struct { int32_t left, top, right, bottom; } RECT;
typedef struct { void *hwnd; uint32_t message; uintptr_t w; intptr_t l; uint32_t time; int32_t x, y; uint32_t priv; } MSG;
typedef struct {
    uint32_t style; intptr_t (*proc)(void *, uint32_t, uintptr_t, intptr_t); int32_t cls_extra, wnd_extra;
    void *instance, *icon, *cursor, *brush; const wchar_t *menu, *name;
} WNDCLASSW;
#define WIN __declspec(dllimport)
WIN void *GetModuleHandleW(const wchar_t *), *LoadCursorW(void *, const wchar_t *), *LoadIconW(void *, const wchar_t *),
    *CreateWindowExW(uint32_t, const wchar_t *, const wchar_t *, uint32_t, int32_t, int32_t, int32_t, int32_t, void *, void *, void *, void *);
WIN uint16_t RegisterClassW(const WNDCLASSW *);
WIN BOOL ShowWindow(void *, int32_t), GetMessageW(MSG *, void *, uint32_t, uint32_t), TranslateMessage(const MSG *),
    DestroyWindow(void *), GetClientRect(void *, RECT *), SetWindowPos(void *, void *, int32_t, int32_t, int32_t, int32_t, uint32_t);
WIN intptr_t DispatchMessageW(const MSG *), DefWindowProcW(void *, uint32_t, uintptr_t, intptr_t);
WIN void PostQuitMessage(int32_t), CoTaskMemFree(void *), CoUninitialize(void);
WIN uintptr_t SetTimer(void *, uintptr_t, uint32_t, void *);
WIN uint32_t GetTempPathW(uint32_t, wchar_t *);
WIN int32_t MultiByteToWideChar(uint32_t, uint32_t, const char *, int32_t, wchar_t *, int32_t),
    WideCharToMultiByte(uint32_t, uint32_t, const wchar_t *, int32_t, char *, int32_t, const char *, BOOL *);
WIN HRESULT CoInitializeEx(void *, uint32_t);

/* Every COM object starts with a pointer to its table; `x[n]` are methods this file does not call. */
typedef struct Env { struct { void *unknown[3]; HRESULT (*create_controller)(struct Env *, void *hwnd, void *handler); } *v; } Env;
typedef struct Controller {
    struct {
        HRESULT (*query)(struct Controller *, const void *, void **); uint32_t (*add_ref)(struct Controller *), (*release)(struct Controller *);
        void *a[3]; HRESULT (*set_bounds)(struct Controller *, RECT); void *b[5];
        HRESULT (*move_focus)(struct Controller *, int32_t); void *c[11];
        HRESULT (*close)(struct Controller *); HRESULT (*get_view)(struct Controller *, struct View **);
    } *v;
} Controller;
typedef struct View {
    struct {
        void *a[6]; HRESULT (*navigate_to_string)(struct View *, const wchar_t *); void *b[25];
        HRESULT (*post_json)(struct View *, const wchar_t *); void *c[1];
        HRESULT (*add_message)(struct View *, void *handler, int64_t *token);
    } *v;
} View;
typedef struct Message { struct { void *a[5]; HRESULT (*as_string)(struct Message *, wchar_t **); } *v; } Message;
#define SLOT(type, method, n) _Static_assert(offsetof(__typeof__(*((type *)0)->v), method) == (n) * sizeof(void *), "slot of " #method)
SLOT(Env, create_controller, 3);
SLOT(Controller, set_bounds, 6); SLOT(Controller, move_focus, 12); SLOT(Controller, close, 24); SLOT(Controller, get_view, 25);
SLOT(View, navigate_to_string, 6); SLOT(View, post_json, 32); SLOT(View, add_message, 34);
SLOT(Message, as_string, 5);

HRESULT CreateCoreWebView2EnvironmentWithOptions(const wchar_t *browser, const wchar_t *data, void *options, void *handler);
int64_t wv_invoke(const uint8_t *message, size_t n, uint8_t *out, size_t cap); /* Blood */

static void *window;
static Controller *controller;
static View *view;
static wchar_t *page;
static int32_t result;  /* what wv_run returns */
static HRESULT failure; /* why, when it is WV_FAILED */
enum { WV_TIMEOUT = 3, WV_FAILED = 4 };

static void finish(int32_t code) { result = code; PostQuitMessage(code); }
static int failed(HRESULT hr) { if (hr < 0) { failure = hr; finish(WV_FAILED); } return hr < 0; }

static wchar_t *wide(const uint8_t *text, size_t n) {
    int32_t len = n ? MultiByteToWideChar(65001, 0, (const char *)text, (int32_t)n, NULL, 0) : 0;
    wchar_t *w = calloc((size_t)len + 1, sizeof *w);
    if (w && len) MultiByteToWideChar(65001, 0, (const char *)text, (int32_t)n, w, len);
    return w;
}

/* The three callbacks WebView2 wants are COM objects that live as long as the program. */
typedef struct { void **v; } Handler;
static HRESULT query(Handler *self, const uint32_t *iid, void **out) {
    /* IUnknown or the one interface behind slot 3, whose id is kept after the methods */
    static const uint32_t unknown[4] = {0, 0, 0xC0, 0x46000000};
    const uint32_t *own = self->v[4];
    int is_unknown = 1, is_own = 1;
    for (int i = 0; i < 4; i++) { is_unknown &= iid[i] == unknown[i]; is_own &= iid[i] == own[i]; }
    *out = is_unknown || is_own ? self : NULL;
    return *out ? 0 : (HRESULT)0x80004002; /* E_NOINTERFACE */
}
static uint32_t count(Handler *self) { (void)self; return 1; }

static HRESULT on_message(Handler *self, View *sender, Message *args) {
    static uint8_t in[65536], out[65536];
    wchar_t *text = NULL;
    (void)self;
    if (args->v->as_string(args, &text) < 0 || !text) return 0;
    int32_t n = WideCharToMultiByte(65001, 0, text, -1, (char *)in, sizeof in, NULL, NULL);
    CoTaskMemFree(text);
    int64_t got = n > 0 ? wv_invoke(in, (size_t)n - 1, out, sizeof out) : -1;
    if (got <= 0) return 0;
    wchar_t *reply = wide(out, (size_t)got);
    if (reply) sender->v->post_json(sender, reply);
    free(reply);
    return 0;
}
static void *message_table[] = {query, count, count, on_message, (uint32_t[]){0x57213f19, 0x49fa00e6, 0x8e89078e, 0xd2cb1ea0}};
static Handler message_handler = {message_table};

static HRESULT on_controller(Handler *self, HRESULT hr, Controller *created) {
    RECT area;
    int64_t token;
    (void)self;
    if (failed(hr)) return 0;
    controller = created;
    controller->v->add_ref(controller);
    if (failed(controller->v->get_view(controller, &view))) return 0;
    GetClientRect(window, &area);
    controller->v->set_bounds(controller, area);
    if (failed(view->v->add_message(view, &message_handler, &token))) return 0;
    if (failed(view->v->navigate_to_string(view, page))) return 0;
    controller->v->move_focus(controller, 0);
    return 0;
}
static void *controller_table[] = {query, count, count, on_controller, (uint32_t[]){0x6c4819f3, 0x4260c9b7, 0xf5c92781, 0x8cf6e7bd}};
static Handler controller_handler = {controller_table};

static HRESULT on_environment(Handler *self, HRESULT hr, Env *env) {
    (void)self;
    if (!failed(hr)) failed(env->v->create_controller(env, window, &controller_handler));
    return 0;
}
static void *environment_table[] = {query, count, count, on_environment, (uint32_t[]){0x4e8a3389, 0x4bd2c9d8, 0x4f12b5b6, 0x4dc16cee}};
static Handler environment_handler = {environment_table};

static intptr_t on_window(void *hwnd, uint32_t message, uintptr_t w, intptr_t l) {
    RECT r;
    switch (message) {
    case 0x0005: /* WM_SIZE */
        if (controller && GetClientRect(hwnd, &r)) controller->v->set_bounds(controller, r);
        return 0;
    case 0x0007: /* WM_SETFOCUS */
        if (controller) controller->v->move_focus(controller, 0);
        return 0;
    case 0x02E0: /* WM_DPICHANGED: the window's new place and size */
        r = *(const RECT *)l;
        SetWindowPos(hwnd, NULL, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x0014);
        return 0;
    case 0x0113: /* WM_TIMER */ finish(WV_TIMEOUT); return 0;
    case 0x0002: /* WM_DESTROY */ PostQuitMessage(result); return 0;
    }
    return DefWindowProcW(hwnd, message, w, l);
}

/* Ends wv_run with `code`. */
void wv_close(int32_t code) { finish(code); }
/* The HRESULT behind WV_FAILED. */
uint32_t wv_error(void) { return (uint32_t)failure; }

/* Shows `html` until the window is closed; stops with WV_TIMEOUT after `limit_ms`, if not 0. */
int32_t wv_run(const uint8_t *html, size_t n, uint32_t limit_ms) {
    static const wchar_t folder[] = L"blood-gate1-webview";
    wchar_t data[300];
    void *instance = GetModuleHandleW(NULL);
    WNDCLASSW cls = {.proc = on_window, .instance = instance, .cursor = LoadCursorW(NULL, (const wchar_t *)32512),
                     .icon = LoadIconW(instance, (const wchar_t *)1), .brush = (void *)6, .name = L"blood-gate1"};
    MSG msg;
    uint32_t len = GetTempPathW(261, data);
    if (!len || len > 261 || !(page = wide(html, n))) return WV_FAILED;
    for (size_t i = 0; i < sizeof folder / sizeof *folder; i++) data[len + i] = folder[i];
    if ((failure = CoInitializeEx(NULL, 2)) < 0) return WV_FAILED;
    RegisterClassW(&cls);
    window = CreateWindowExW(0, cls.name, L"Blood and WebView2", 0x00CF0000, (int32_t)0x80000000, 0, 900, 600, NULL, NULL, instance, NULL);
    if (!window) return WV_FAILED;
    ShowWindow(window, 5);
    if (limit_ms) SetTimer(window, 1, limit_ms, NULL);
    if (!failed(CreateCoreWebView2EnvironmentWithOptions(NULL, data, NULL, &environment_handler)))
        while (GetMessageW(&msg, NULL, 0, 0) > 0) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    if (controller) { controller->v->close(controller); controller->v->release(controller); controller = NULL; }
    if (result) DestroyWindow(window);
    CoUninitialize();
    return result;
}

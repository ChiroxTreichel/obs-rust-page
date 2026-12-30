// Surfman 0.14's WGL backend requires WGL_NV_DX_interop even for
// SoftwareRenderingContext. Detect unsupported Windows runners explicitly.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <GL/gl.h>
#include <stdio.h>
#include <string.h>

typedef const char *(WINAPI *get_extensions_fn)(HDC);

int main(void)
{
    HWND window = CreateWindowW(L"STATIC", L"", WS_POPUP, 0, 0, 32, 32, NULL, NULL,
                                GetModuleHandleW(NULL), NULL);
    if (!window) return 1;
    HDC dc = GetDC(window);
    PIXELFORMATDESCRIPTOR fmt = {0};
    fmt.nSize = sizeof(fmt);
    fmt.nVersion = 1;
    fmt.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    fmt.iPixelType = PFD_TYPE_RGBA;
    fmt.cColorBits = 32;
    fmt.cDepthBits = 24;
    fmt.cStencilBits = 8;
    int index = ChoosePixelFormat(dc, &fmt);
    if (!index || !SetPixelFormat(dc, index, &fmt)) return 1;
    HGLRC context = wglCreateContext(dc);
    if (!context || !wglMakeCurrent(dc, context)) return 1;
    get_extensions_fn get = (get_extensions_fn)wglGetProcAddress("wglGetExtensionsStringARB");
    const char *extensions = get ? get(dc) : NULL;
    int available = 0;
    for (const char *p = extensions; p && *p;) {
        size_t len = strcspn(p, " ");
        if (len == strlen("WGL_NV_DX_interop") && !strncmp(p, "WGL_NV_DX_interop", len))
            available = 1;
        p += len;
        p += strspn(p, " ");
    }
    printf("OpenGL %s, WGL_NV_DX_interop=%d\n", (const char *)glGetString(GL_VERSION), available);
    wglMakeCurrent(NULL, NULL);
    wglDeleteContext(context);
    ReleaseDC(window, dc);
    DestroyWindow(window);
    return available ? 0 : 2;
}

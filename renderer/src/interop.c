// Windows only. All entry points run on the Servo thread with its WGL
// context current. The private interop texture avoids mixing WGL locks and
// DXGI keyed mutexes on the same resource.
#define WIN32_LEAN_AND_MEAN
#define COBJMACROS
#include <windows.h>
#include <d3d11.h>
#include <GL/gl.h>
#include <stdint.h>
#include <stdlib.h>

typedef HANDLE (WINAPI *OpenDevice)(void *);
typedef BOOL (WINAPI *CloseDevice)(HANDLE);
typedef HANDLE (WINAPI *Register)(HANDLE,void *,GLuint,GLenum,GLenum);
typedef BOOL (WINAPI *Unregister)(HANDLE,HANDLE);
typedef BOOL (WINAPI *Lock)(HANDLE,GLint,HANDLE *);

struct bridge {
    ID3D11Device *device;
    ID3D11DeviceContext *ctx;
    HANDLE interop;
    OpenDevice open;
    CloseDevice close;
    Register attach;
    Unregister detach;
    Lock lock, unlock;
};
struct output {
    struct bridge *bridge;
    ID3D11Texture2D *local, *shared;
    IDXGIKeyedMutex *mutex;
    HANDLE object;
    uint32_t handle;
};

void dx_close(struct bridge *b)
{
    if (b->interop) b->close(b->interop);
    if (b->ctx) ID3D11DeviceContext_Release(b->ctx);
    if (b->device) ID3D11Device_Release(b->device);
    free(b);
}

struct bridge *dx_open(void)
{
    if (!wglGetCurrentContext()) return NULL;
    struct bridge *b = calloc(1,sizeof(*b));
    if (!b) return NULL;
#define LOAD(field, type, name) do { \
    PROC p = wglGetProcAddress(name); \
    if ((uintptr_t)p <= 3 || (intptr_t)p == -1) goto fail; \
    b->field = (type)p; \
} while(0)
    LOAD(open, OpenDevice, "wglDXOpenDeviceNV");
    LOAD(close, CloseDevice, "wglDXCloseDeviceNV");
    LOAD(attach, Register, "wglDXRegisterObjectNV");
    LOAD(detach, Unregister, "wglDXUnregisterObjectNV");
    LOAD(lock, Lock, "wglDXLockObjectsNV");
    LOAD(unlock, Lock, "wglDXUnlockObjectsNV");
#undef LOAD
    if (FAILED(D3D11CreateDevice(NULL,D3D_DRIVER_TYPE_HARDWARE,NULL,0,NULL,0,
            D3D11_SDK_VERSION,&b->device,NULL,&b->ctx))) goto fail;
    b->interop = b->open(b->device);
    if (b->interop) return b;
fail:
    dx_close(b);
    return NULL;
}

void dx_destroy(struct output *o)
{
    if (o->object) o->bridge->detach(o->bridge->interop,o->object);
    if (o->mutex) IDXGIKeyedMutex_Release(o->mutex);
    if (o->shared) ID3D11Texture2D_Release(o->shared);
    if (o->local) ID3D11Texture2D_Release(o->local);
    // GetSharedHandle returns a legacy resource handle, not an NT handle.
    free(o);
}

struct output *dx_create(struct bridge *b, uint32_t w, uint32_t h, GLuint texture)
{
    struct output *o=calloc(1,sizeof(*o));
    if (!o) return NULL;
    o->bridge=b;
    D3D11_TEXTURE2D_DESC desc={0};
    desc.Width=w; desc.Height=h;
    desc.ArraySize=desc.MipLevels=desc.SampleDesc.Count=1;
    desc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.BindFlags=D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
    IDXGIResource *resource=NULL;
    HANDLE handle=NULL;
    if (FAILED(ID3D11Device_CreateTexture2D(b->device,&desc,NULL,&o->local))) goto fail;
    desc.MiscFlags=D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX;
    if (FAILED(ID3D11Device_CreateTexture2D(b->device,&desc,NULL,&o->shared))) goto fail;
    if (FAILED(ID3D11Texture2D_QueryInterface(o->shared,&IID_IDXGIKeyedMutex,(void **)&o->mutex))) goto fail;
    if (FAILED(ID3D11Texture2D_QueryInterface(o->shared,&IID_IDXGIResource,(void **)&resource))) goto fail;
    HRESULT hr=IDXGIResource_GetSharedHandle(resource,&handle);
    IDXGIResource_Release(resource);
    if (FAILED(hr) || !handle || (uintptr_t)handle>=UINT32_MAX) goto fail;
    o->handle=(uint32_t)(uintptr_t)handle;
    // WGL_ACCESS_READ_WRITE_NV = 1. D3D11 resources don't need DXSetResourceShareHandleNV.
    o->object=b->attach(b->interop,o->local,texture,GL_TEXTURE_2D,1);
    if (o->object) return o;
fail:
    dx_destroy(o);
    return NULL;
}

int dx_lock(struct output *o)
{
    return o->bridge->lock(o->bridge->interop,1,&o->object);
}
uint32_t dx_finish(struct output *o, int valid)
{
    struct bridge *b=o->bridge;
    if (!b->unlock(b->interop,1,&o->object) || !valid) return 0;
    if (IDXGIKeyedMutex_AcquireSync(o->mutex,0,0)!=S_OK) return 0;
    ID3D11DeviceContext_CopyResource(b->ctx,(ID3D11Resource *)o->shared,(ID3D11Resource *)o->local);
    ID3D11DeviceContext_Flush(b->ctx);
    return IDXGIKeyedMutex_ReleaseSync(o->mutex,1)==S_OK ? o->handle : 0;
}

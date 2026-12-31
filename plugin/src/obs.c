// Compile the ABI-sensitive source descriptor against the host SDK. Rust owns
// source state, scheduling, process supervision and the shared frame mailbox.
#include <obs.h>
#include <util/platform.h>
#include <stdio.h>
#include <string.h>

#ifdef _WIN32
#define HELPER "rust-page-renderer.exe"
#else
#define HELPER "rust-page-renderer"
#endif

struct source {
    obs_source_t *owner;
    void *state;
    gs_texture_t *texture;
#ifdef _WIN32
    gs_texture_t *shared;
    uint32_t handle;
#endif
    uint64_t generation;
};
extern bool rp_start(const char *, const char *);
extern void *rp_create(const char *, obs_source_t *);
extern void rp_destroy(void *);
extern void rp_update(void *, obs_data_t *, double);
extern void rp_flag(void *, int, bool);
extern void rp_input(void *, int, int, int, int, int, uint32_t, const char *);
extern void rp_action(void *, const char *);
extern uint32_t rp_size(void *, bool);
extern uint64_t rp_generation(void *);
extern void rp_frame(void *, struct source *, uint64_t);

uint32_t rp_version(void) { return LIBOBS_API_VER; }
void rp_log(const char *msg) { blog(LOG_INFO, "[obs-rust-page] %s", msg); }

static void invalidate(struct source *s)
{
    if (s->texture) gs_texture_destroy(s->texture);
    s->texture = NULL;
#ifdef _WIN32
    if (s->shared) gs_texture_destroy(s->shared);
    s->shared = NULL;
    s->handle = 0;
#endif
}

void rp_audio(obs_weak_source_t *weak, const float *samples, uint32_t frames, uint32_t rate)
{
    obs_source_t *owner = obs_weak_source_get_source(weak);
    if (!owner) return;
    if (obs_source_active(owner) && obs_source_audio_active(owner)) {
        struct obs_source_audio packet = {0};
        packet.data[0] = (const uint8_t *)samples;
        packet.frames = frames;
        packet.speakers = SPEAKERS_STEREO;
        packet.format = AUDIO_FORMAT_FLOAT;
        packet.samples_per_sec = rate;
        packet.timestamp = os_gettime_ns();
        obs_source_output_audio(owner, &packet);
    }
    obs_source_release(owner);
}

static void update(void *data, obs_data_t *settings)
{
    struct source *s = data;
    struct obs_video_info video;
    double fps = obs_get_video_info(&video) && video.fps_den ? (double)video.fps_num / video.fps_den : 60.0;
    obs_source_set_audio_active(s->owner, obs_data_get_bool(settings, "audio"));
    rp_update(s->state, settings, fps);
}

static void *create(obs_data_t *settings, obs_source_t *owner)
{
    struct source *s = bzalloc(sizeof(*s));
    s->owner = owner;
    s->state = rp_create(obs_source_get_uuid(owner), owner);
    if (!s->state) { bfree(s); return NULL; }
    update(s, settings);
    rp_flag(s->state, 0, obs_source_showing(owner));
    rp_flag(s->state, 1, obs_source_active(owner));
    return s;
}

static void destroy(void *data)
{
    struct source *s = data;
    rp_destroy(s->state);
    obs_enter_graphics();
    invalidate(s);
    obs_leave_graphics();
    bfree(s);
}

static void tick(void *data, float seconds)
{
    UNUSED_PARAMETER(seconds);
    struct source *s = data;
    uint64_t generation = rp_generation(s->state);
    if (generation != s->generation) {
        obs_enter_graphics();
        invalidate(s);
        obs_leave_graphics();
        s->generation = generation;
    }
}

#ifdef _WIN32
// Cache a private OBS texture so paused pages do not hold the keyed mutex.
bool rp_copy_shared(struct source *s, uint32_t handle, uint32_t w, uint32_t h)
{
    if (gs_get_device_type()!=GS_DEVICE_DIRECT3D_11 || !gs_shared_texture_available())
        return false;
    if (!s->shared || s->handle!=handle) {
        invalidate(s);
        s->shared=gs_texture_open_shared(handle);
        if (!s->shared || gs_texture_get_width(s->shared)!=w ||
            gs_texture_get_height(s->shared)!=h ||
            gs_texture_get_color_format(s->shared)!=GS_RGBA_UNORM) {
            invalidate(s);
            return false;
        }
        s->handle=handle;
        s->texture=gs_texture_create(w,h,GS_RGBA_UNORM,1,NULL,0);
    }
    if (!s->texture || gs_texture_acquire_sync(s->shared,1,0)!=0) {
        invalidate(s);
        return false;
    }
    gs_copy_texture(s->texture,s->shared);
    if (gs_texture_release_sync(s->shared,0)!=0) {
        invalidate(s);
        return false;
    }
    return true;
}
#endif

void rp_upload(struct source *s, const uint8_t *rgba, uint32_t w, uint32_t h)
{
#ifdef _WIN32
    if (s->shared) invalidate(s);
#endif
    if (s->texture && (gs_texture_get_width(s->texture)!=w || gs_texture_get_height(s->texture)!=h))
        invalidate(s);
    if (!s->texture)
        s->texture = gs_texture_create(w, h, GS_RGBA, 1, NULL, GS_DYNAMIC);
    if (s->texture) gs_texture_set_image(s->texture, rgba, w * 4, false);
}

static void render(void *data, gs_effect_t *unused)
{
    UNUSED_PARAMETER(unused);
    struct source *s = data;
    // A settings change may have landed between video_tick and this draw.
    uint64_t generation = rp_generation(s->state);
    if (generation != s->generation) {
        invalidate(s);
        s->generation = generation;
    }
    rp_frame(s->state, s, generation);
    if (!s->texture) return;
    gs_effect_t *effect = obs_get_base_effect(OBS_EFFECT_DEFAULT);
    bool srgb = gs_framebuffer_srgb_enabled();
    gs_enable_framebuffer_srgb(true);
    gs_blend_state_push();
    gs_blend_function(GS_BLEND_ONE, GS_BLEND_INVSRCALPHA);
    gs_effect_set_texture(gs_effect_get_param_by_name(effect, "image"), s->texture);
    while (gs_effect_loop(effect, "DrawSrgbDecompress"))
        gs_draw_sprite(s->texture, GS_FLIP_V, 0, 0);
    gs_blend_state_pop();
    gs_enable_framebuffer_srgb(srgb);
}

static void defaults(obs_data_t *d)
{
    obs_data_set_default_int(d, "width", 1280);
    obs_data_set_default_int(d, "height", 720);
    obs_data_set_default_int(d, "zoom", 100);
    obs_data_set_default_int(d, "custom_fps", 30);
    obs_data_set_default_int(d, "background_fps", 1);
    obs_data_set_default_bool(d, "transparent", true);
    obs_data_set_default_bool(d, "pause", true);
    obs_data_set_default_bool(d, "dirty", true);
    obs_data_set_default_bool(d, "recover", true);
}
static bool changed(obs_properties_t *props, obs_property_t *p, obs_data_t *d)
{
    UNUSED_PARAMETER(p);
    bool local = obs_data_get_bool(d, "local");
    obs_property_set_visible(obs_properties_get(props, "file"), local);
    obs_property_set_visible(obs_properties_get(props, "url"), !local);
    obs_property_set_visible(obs_properties_get(props, "custom_fps"), obs_data_get_int(d, "fps")==-2);
    obs_property_set_visible(obs_properties_get(props, "color"), !obs_data_get_bool(d, "transparent"));
    obs_property_set_visible(obs_properties_get(props, "audio_info"), obs_data_get_bool(d, "audio"));
    obs_property_set_enabled(obs_properties_get(props, "isolated"), !obs_data_get_bool(d, "audio"));
    obs_property_set_enabled(obs_properties_get(props, "disk"), obs_data_get_bool(d, "persist"));
    obs_property_set_enabled(obs_properties_get(props, "background_fps"),
        !obs_data_get_bool(d, "pause") && !obs_data_get_bool(d, "unload"));
    return true;
}
static bool clicked(obs_properties_t *props, obs_property_t *p, void *data)
{
    UNUSED_PARAMETER(props);
    if (data) rp_action(((struct source *)data)->state, obs_property_name(p));
    return false;
}
static obs_properties_t *properties(void *data)
{
    UNUSED_PARAMETER(data);
    obs_properties_t *p = obs_properties_create();
    obs_properties_add_bool(p, "local", "Lokale HTML-Datei und Assets im Ordner erlauben");
    obs_properties_add_path(p, "file", "Datei", OBS_PATH_FILE, "HTML (*.html *.htm)", NULL);
    obs_properties_add_text(p, "url", "URL (HTTP oder HTTPS)", OBS_TEXT_PASSWORD);
    obs_properties_add_int(p, "width", "Breite", 1, 4096, 1);
    obs_properties_add_int(p, "height", "Höhe", 1, 4096, 1);
    obs_property_t *fps = obs_properties_add_list(p, "fps", "FPS-Limit", OBS_COMBO_TYPE_LIST, OBS_COMBO_FORMAT_INT);
    obs_property_list_add_int(fps, "Automatisch (max. 60)", 0);
    obs_property_list_add_int(fps, "OBS-Framerate", -1);
    const int rates[] = {1,5,10,15,24,30,50,60,120};
    for (size_t i=0; i<sizeof(rates)/sizeof(int); i++) {
        char label[16];
        snprintf(label, sizeof(label), "%d FPS", rates[i]);
        obs_property_list_add_int(fps, label, rates[i]);
    }
    obs_property_list_add_int(fps, "Benutzerdefiniert", -2);
    obs_properties_add_int(p, "custom_fps", "Eigene FPS", 1, 240, 1);
    obs_properties_add_int(p, "zoom", "Zoom (%)", 25, 500, 5);
    obs_properties_add_bool(p, "transparent", "Transparenter Hintergrund");
    obs_properties_add_color(p, "color", "Hintergrundfarbe");
    obs_properties_add_text(p, "css", "Benutzerdefiniertes CSS", OBS_TEXT_MULTILINE);
    obs_properties_add_text(p, "agent", "User-Agent (leer für Standard)", OBS_TEXT_DEFAULT);
    obs_properties_add_bool(p, "dirty", "Adaptiv – nur geänderte Frames zeichnen");
    obs_properties_add_bool(p, "pause", "Rendering bei Unsichtbarkeit pausieren (Seite bleibt geladen)");
    obs_properties_add_int(p, "background_fps", "Hintergrund-FPS", 1, 30, 1);
    obs_properties_add_bool(p, "unload", "Unsichtbare Seite entladen (beendet JavaScript und Netzwerk)");
    obs_properties_add_bool(p, "refresh", "Bei Aktivierung neu laden");
    obs_properties_add_bool(p, "recover", "Renderer nach Absturz neu starten");
    obs_property_t *backend = obs_properties_add_list(p, "software", "Servo / WebRender", OBS_COMBO_TYPE_LIST, OBS_COMBO_FORMAT_INT);
    obs_property_list_add_int(backend, "OpenGL Offscreen + CPU-Transfer (Fallback)", 0);
    obs_property_list_add_int(backend, "Software-Kontext + CPU-Transfer (Fallback)", 1);
#ifdef _WIN32
    obs_property_list_add_int(backend, "D3D11 / WGL (experimentell, CPU-Fallback)", 2);
#endif
    obs_properties_add_bool(p, "audio", "Audio über OBS steuern (eigenes Profil für diese Quelle)");
    obs_properties_add_text(p, "audio_info", "Für kurze Audiodateien und die Tonspur von WebM- und MP4-Videos. In den erweiterten Audioeigenschaften die Stream-Spur prüfen. Das eigene Profil kann eine neue Anmeldung erfordern.", OBS_TEXT_INFO);
    obs_properties_add_bool(p, "isolated", "Isoliertes Profil (eigener Prozess)");
    obs_properties_add_bool(p, "persist", "Cookies und Webspeicher im OBS-Profilordner speichern");
    obs_properties_add_bool(p, "disk", "HTTP-Cache auf Datenträger speichern");
    obs_properties_add_bool(p, "events", "OBS-Sichtbarkeit und Aktivität an Seite melden (keine Steuerung)");
    obs_properties_add_bool(p, "diagnostics", "Diagnose im OBS-Protokoll");
    obs_properties_add_button2(p, "reload", "Seite aktualisieren", clicked, NULL);
    obs_properties_add_button2(p, "restart", "WebView neu starten", clicked, NULL);
    obs_properties_add_button2(p, "clear", "Cache des Profils leeren und Seite aktualisieren", clicked, NULL);
    obs_properties_add_button2(p, "cookies", "Cookies des Profils löschen", clicked, NULL);
    obs_properties_add_button2(p, "stats", "Diagnose ins OBS-Protokoll schreiben", clicked, NULL);
    const char *names[] = {"local","fps","transparent","persist","pause","unload","audio"};
    for (size_t i=0; i<sizeof(names)/sizeof(char *); i++)
        obs_property_set_modified_callback(obs_properties_get(p,names[i]),changed);
    return p;
}

static void *state(void *data) { return ((struct source *)data)->state; }
static const char *name(void *unused) { UNUSED_PARAMETER(unused); return "Rust Browser"; }
static uint32_t width(void *s) {return rp_size(state(s), false);}
static uint32_t height(void *s) {return rp_size(state(s), true);}
static void show(void *s) {rp_flag(state(s),0,true);}
static void hide(void *s) {rp_flag(state(s),0,false);}
static void activate(void *s) {rp_flag(state(s),1,true);}
static void deactivate(void *s) {rp_flag(state(s),1,false);}
static void focus(void *s,bool on) {rp_input(state(s),0,0,0,on,0,0,NULL);}
static void move_mouse(void *s,const struct obs_mouse_event *e,bool leave)
{rp_input(state(s),1,e->x,e->y,leave,0,e->modifiers,NULL);}
static void click(void *s,const struct obs_mouse_event *e,int32_t button,bool up,uint32_t count)
{UNUSED_PARAMETER(count);rp_input(state(s),2,e->x,e->y,button,up,e->modifiers,NULL);}
static void wheel(void *s,const struct obs_mouse_event *e,int dx,int dy)
{rp_input(state(s),3,e->x,e->y,dx,dy,e->modifiers,NULL);}
static void key(void *s,const struct obs_key_event *e,bool up)
{rp_input(state(s),4,0,0,(int)e->native_vkey,up,e->modifiers,e->text);}

bool rp_register(obs_module_t *module)
{
    char *helper = obs_find_module_file(module, HELPER);
    char *profiles = obs_module_get_config_path(module, "profiles");
    bool ok = helper && profiles && rp_start(helper, profiles);
    bfree(helper);
    bfree(profiles);
    if (!ok) {
        blog(LOG_ERROR, "[obs-rust-page] Renderer im Plugin-Datenordner fehlt oder Start fehlgeschlagen");
        return false;
    }
    struct obs_source_info info = {0};
    info.id = "obs_rust_page";
    info.type = OBS_SOURCE_TYPE_INPUT;
    info.output_flags = OBS_SOURCE_VIDEO | OBS_SOURCE_AUDIO | OBS_SOURCE_CUSTOM_DRAW | OBS_SOURCE_INTERACTION;
    info.get_name = name;
    info.create = create;
    info.destroy = destroy;
    info.get_defaults = defaults;
    info.get_properties = properties;
    info.update = update;
    info.get_width = width;
    info.get_height = height;
    info.show = show;
    info.hide = hide;
    info.activate = activate;
    info.deactivate = deactivate;
    info.video_tick = tick;
    info.video_render = render;
    info.mouse_click = click;
    info.mouse_move = move_mouse;
    info.mouse_wheel = wheel;
    info.key_click = key;
    info.focus = focus;
    obs_register_source(&info);
    return true;
}

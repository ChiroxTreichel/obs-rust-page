// Exercise the module through the real OBS loader and graphics API.
#include <obs.h>
#include <obs-nix-platform.h>
#include <X11/Xlib.h>
#include <util/platform.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

#define CHECK(test) do { if (!(test)) {fprintf(stderr, "FAILED line %d: %s\n", __LINE__, #test); exit(1);} } while (0)
static bool sample(obs_source_t *src, int channel)
{
    obs_enter_graphics();
    gs_texrender_t *tex=gs_texrender_create(GS_RGBA, GS_ZS_NONE);
    gs_stagesurf_t *surface=gs_stagesurface_create(256,128,GS_RGBA);
    CHECK(gs_texrender_begin(tex,256,128));
    struct vec4 clear={0};
    gs_clear(GS_CLEAR_COLOR,&clear,0,0);
    gs_ortho(0,256,0,128,-100,100);
    obs_source_video_render(src);
    gs_texrender_end(tex);
    gs_stage_texture(surface,gs_texrender_get_texture(tex));
    uint8_t *pixels;
    uint32_t pitch;
    CHECK(gs_stagesurface_map(surface,&pixels,&pitch));
    uint8_t *p=pixels+32*pitch+32*4;
    uint8_t *bottom=pixels+96*pitch+32*4;
    bool ok=bottom[3]==0 && (channel ? p[channel]>245 && p[3]==255 :
                 p[0]>120 && p[0]<135 && p[1]==0 && p[3]>=126 && p[3]<=129);
    if(ok) fprintf(stderr,"RGBA=(%u,%u,%u,%u) bottom alpha=%u\n",p[0],p[1],p[2],p[3],bottom[3]);
    gs_stagesurface_unmap(surface);
    gs_stagesurface_destroy(surface);
    gs_texrender_destroy(tex);
    obs_leave_graphics();
    return ok;
}
static void expect_frame(obs_source_t *src, int channel)
{
    for (int i=0;i<200;i++){
        os_sleep_ms(50);
        if(sample(src,channel))return;
    }
    CHECK(false);
}
int main(int argc, char **argv)
{
    CHECK(argc==4);
    XInitThreads();
    Display *display=XOpenDisplay(NULL);
    CHECK(display);
    obs_set_nix_platform(OBS_NIX_PLATFORM_X11_EGL);
    obs_set_nix_platform_display(display);
    CHECK(obs_startup("en-US","target/smoke-config",NULL));
    struct obs_video_info video={.graphics_module="libobs-opengl",.fps_num=30,.fps_den=1,
        .base_width=256,.base_height=128,.output_width=256,.output_height=128,.output_format=VIDEO_FORMAT_RGBA};
    CHECK(obs_reset_video(&video)==OBS_VIDEO_SUCCESS);
    obs_module_t *module=NULL;
    CHECK(obs_open_module(&module,argv[1],argv[2])==MODULE_SUCCESS);
    CHECK(obs_init_module(module));
    CHECK(!strcmp(obs_source_get_display_name("obs_rust_page"),"Rust Browser"));
    obs_data_t *d=obs_data_create();
    obs_data_set_bool(d,"local",true);
    obs_data_set_string(d,"file",argv[3]);
    obs_data_set_int(d,"width",256);
    obs_data_set_int(d,"height",128);
    obs_data_set_bool(d,"diagnostics",true);
    obs_data_set_bool(d,"unload",true);
    obs_data_set_int(d,"software",getenv("TEST_SOFTWARE") ? 1 : 0);
    obs_source_t *a=obs_source_create("obs_rust_page","A",d,NULL);
    obs_source_t *b=obs_source_create("obs_rust_page","B",d,NULL);
    CHECK(a && b && obs_source_get_width(a)==256 && obs_source_get_height(a)==128);
    obs_properties_t *props=obs_source_properties(a);
    CHECK(obs_properties_get(props,"url") && obs_properties_get(props,"fps"));
    obs_source_inc_active(a);
    obs_source_inc_showing(b);
    expect_frame(a,0);
    expect_frame(b,0);
    struct obs_mouse_event mouse={.x=32,.y=32};
    obs_source_send_focus(a,true);
    obs_source_send_mouse_move(a,&mouse,false);
    obs_source_send_mouse_click(a,&mouse,MOUSE_LEFT,false,1);
    obs_source_send_mouse_click(a,&mouse,MOUSE_LEFT,true,1);
    expect_frame(a,1);
    struct obs_key_event key={.text="ö"};
    obs_source_send_key_click(a,&key,false);
    obs_source_send_key_click(a,&key,true);
    expect_frame(a,2);
    expect_frame(b,0);
    obs_source_dec_active(a);
    os_sleep_ms(300);
    obs_source_inc_active(a);
    expect_frame(a,0);
    obs_data_set_string(d,"css","div { background:blue !important }");
    obs_data_set_int(d,"width",320);
    obs_source_update(a,d);
    expect_frame(a,2);
    CHECK(obs_source_get_width(a)==320);
    obs_property_button_clicked(obs_properties_get(props,"stats"),a);
    os_sleep_ms(200);
    obs_properties_destroy(props);
    obs_source_dec_active(a);
    obs_source_dec_showing(b);
    obs_source_release(a);
    obs_source_release(b);
    obs_data_release(d);
    obs_shutdown();
    XCloseDisplay(display);
    puts("PASS Rust Browser / libobs");
}

// Exercise the module through the real OBS loader and graphics API.
#include <obs.h>
#include <obs-nix-platform.h>
#include <X11/Xlib.h>
#include <util/platform.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <stdatomic.h>
#include <math.h>

#define CHECK(test) do { if (!(test)) {fprintf(stderr, "FAILED line %d: %s\n", __LINE__, #test); exit(1);} } while (0)
static bool sample(obs_source_t *src, int channel, int video_alpha)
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
    if (video_alpha >= 0) {
        uint8_t *right=pixels+32*pitch+72*4;
        ok=p[channel]>235 && p[2-channel]<20 && p[3]==255 && right[3]==video_alpha;
        fprintf(stderr,"Video RGBA=(%u,%u,%u,%u) right alpha=%u\n",p[0],p[1],p[2],p[3],right[3]);
    }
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
        if(sample(src,channel,-1))return;
    }
    CHECK(false);
}
struct levels {atomic_uint left, right, mixed, peak;};

static void clear_levels(struct levels *levels)
{
    levels->left=levels->right=levels->mixed=levels->peak=0;
}

static void capture(void *data, obs_source_t *owner, const struct audio_data *audio, bool muted)
{
    UNUSED_PARAMETER(owner);
    struct levels *levels = data;
    CHECK(audio->data[0] && audio->data[1] && audio->timestamp);
    // The source callback receives pre-fader samples even when muted.
    // Only the raw output callbacks can confirm what the stream receives.
    UNUSED_PARAMETER(muted);
    unsigned left=0, right=0;
    float peak=0;
    for (uint32_t i=0; i<audio->frames; ++i) {
        float l=fabsf(((float *)audio->data[0])[i]), r=fabsf(((float *)audio->data[1])[i]);
        if (l > 0.05f) ++left;
        if (r > 0.05f) ++right;
        if (l > peak) peak=l;
        if (r > peak) peak=r;
    }
    unsigned scaled=(unsigned)(peak*100000);
    if (scaled > levels->peak) levels->peak=scaled;
    if (left && right) atomic_fetch_add(&levels->mixed,1);
    atomic_fetch_add(&levels->left,left);
    atomic_fetch_add(&levels->right,right);
}

static void mix_output(void *param, size_t index, struct audio_data *data)
{
    UNUSED_PARAMETER(index);
    capture(param, NULL, data, false);
}

static void check_audio(obs_source_t *a, obs_source_t *b, obs_data_t *d)
{
    struct levels signal={0}, silent={0}, track1={0}, track2={0};
    obs_set_output_source(0,a);
    obs_source_set_audio_mixers(a,1);
    obs_add_raw_audio_callback(0,NULL,mix_output,&track1);
    obs_add_raw_audio_callback(1,NULL,mix_output,&track2);
    CHECK(!obs_source_audio_active(a));
    CHECK(obs_source_get_output_flags(a) & OBS_SOURCE_AUDIO);
    obs_source_add_audio_capture_callback(a,capture,&signal);
    obs_source_add_audio_capture_callback(b,capture,&silent);
    obs_source_inc_active(b);
    obs_data_set_bool(d,"audio",true);
    char *test=realpath("tests/pages/audio.html",NULL);
    CHECK(test);
    obs_data_set_string(d,"file",test);
    free(test);
    obs_source_update(a,d);
    for (int i=0;i<240 && (signal.left<16000 || signal.right<8000);i++) os_sleep_ms(50);
    fprintf(stderr,"Audio samples above threshold L=%u R=%u mixed=%u other=%u/%u\n",
            signal.left,signal.right,signal.mixed,silent.left,silent.right);
    CHECK(obs_source_audio_active(a) && !obs_source_audio_active(b));
    CHECK(signal.left>=16000 && signal.right>=8000 && signal.mixed==0);
    CHECK(silent.left==0 && silent.right==0);
    for (int i=0;i<80 && (track1.left<14000 || track1.right<7000);i++) os_sleep_ms(50);
    fprintf(stderr,"OBS track 1 L=%u R=%u, track 2 L=%u R=%u\n",
            track1.left,track1.right,track2.left,track2.right);
    CHECK(track1.left>=14000 && track1.right>=7000);
    CHECK(!track2.left && !track2.right);
    os_sleep_ms(500);
    unsigned reference=track1.peak;
    CHECK(reference>14000 && reference<20000);
    // Repeat the same alert after switching tracks, then reproduce an
    // old video-only source saved with no output tracks (mask zero).
    const struct { uint32_t mask; bool mute; float gain; } cases[]={
        {2,true,1.f}, {2,false,.5f}, {2,false,1.f}, {0,false,1.f},
    };
    for (size_t i=0;i<sizeof(cases)/sizeof(cases[0]);i++) {
        obs_source_set_audio_mixers(a,cases[i].mask);
        obs_source_set_muted(a,cases[i].mute);
        obs_source_set_volume(a,cases[i].gain);
        clear_levels(&signal);
        clear_levels(&track1);
        clear_levels(&track2);
        obs_properties_t *props=obs_source_properties(a);
        obs_property_button_clicked(obs_properties_get(props,"reload"),a);
        obs_properties_destroy(props);
        for (int j=0;j<160 && (signal.left<16000 || signal.right<8000);j++) os_sleep_ms(50);
        os_sleep_ms(500);
        fprintf(stderr,"OBS mask=%u muted=%d volume=%.1f incoming=%u/%u peaks=%.5f/%.5f\n",
                cases[i].mask,cases[i].mute,cases[i].gain,signal.left,signal.right,
                track1.peak/100000.f,track2.peak/100000.f);
        CHECK(signal.left>=16000 && signal.right>=8000 && !signal.mixed);
        CHECK(!track1.peak && !silent.peak);
        if (!cases[i].mask || cases[i].mute) {
            CHECK(!track2.peak);
        } else {
            CHECK(fabsf(track2.peak-reference*cases[i].gain)<reference*.02f);
        }
    }
    obs_remove_raw_audio_callback(0,mix_output,&track1);
    obs_remove_raw_audio_callback(1,mix_output,&track2);
    obs_set_output_source(0,NULL);
    obs_source_remove_audio_capture_callback(a,capture,&signal);
    obs_source_remove_audio_capture_callback(b,capture,&silent);
    obs_source_dec_active(b);
    obs_data_set_bool(d,"audio",false);
    obs_source_update(a,d);
    for (int i=0;i<40 && obs_source_audio_active(a);i++) os_sleep_ms(50);
    CHECK(!obs_source_audio_active(a));
}

// Two time windows in each clip. Read back the OBS picture while the
// corresponding channel is audible on the actual program output.
static void check_video(obs_source_t *a, obs_data_t *d)
{
    struct levels mix={0};
    obs_set_output_source(0,a);
    obs_source_set_audio_mixers(a,1);
    obs_add_raw_audio_callback(0,NULL,mix_output,&mix);
    obs_data_set_bool(d,"audio",true);
    obs_data_set_int(d,"width",256);
    obs_data_set_string(d,"css","");
    const char *pages[]={"tests/media/video.html","tests/media/mp4.html"};
    for (size_t i=0;i<2;i++) {
        char *path=realpath(pages[i],NULL);
        CHECK(path);
        clear_levels(&mix);
        obs_data_set_string(d,"file",path);
        free(path);
        obs_source_update(a,d);
        for (int j=0;j<600 && mix.left<2500;j++) os_sleep_ms(20);
        fprintf(stderr,"%s first channel L=%u R=%u\n",pages[i],mix.left,mix.right);
        CHECK(mix.left>=2500 && !mix.right);
        CHECK(sample(a,0,i ? 255 : 0));
        for (int j=0;j<150 && mix.right<2500;j++) os_sleep_ms(20);
        fprintf(stderr,"%s second channel L=%u R=%u\n",pages[i],mix.left,mix.right);
        CHECK(mix.left>=9000 && mix.right>=2500 && !mix.mixed);
        CHECK(sample(a,2,i ? 255 : 0));
        os_sleep_ms(700);
        CHECK(mix.right>=9000 && !mix.mixed);
    }
    obs_remove_raw_audio_callback(0,mix_output,&mix);
    obs_set_output_source(0,NULL);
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
    struct obs_audio_info audio={.samples_per_sec=getenv("TEST_SOFTWARE") ? 44100 : 48000,
        .speakers=SPEAKERS_STEREO};
    CHECK(obs_reset_audio(&audio));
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
    check_audio(a,b,d);
    check_video(a,d);
    obs_source_dec_active(a);
    obs_source_dec_showing(b);
    obs_source_release(a);
    obs_source_release(b);
    obs_data_release(d);
    obs_shutdown();
    XCloseDisplay(display);
    puts("PASS Rust Browser / libobs");
}

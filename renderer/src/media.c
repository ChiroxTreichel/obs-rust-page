// FFmpeg ABI adapter, loaded only by the renderer. No filenames or URLs cross
// this boundary. Servo already fetched the finite clip under its origin policy.
#include <errno.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/imgutils.h>
#include <libavutil/pixdesc.h>
#include <libswresample/swresample.h>
#include <libswscale/swscale.h>

#ifdef _WIN32
#define EXPORT __declspec(dllexport)
#else
#define EXPORT __attribute__((visibility("default")))
#endif

#define RATE 48000
#define LIMIT (120 * RATE)
#define MAX_PACKETS 16384
#define MAX_BYTES (16 * 1024 * 1024)
#define MAX_PIXELS (1920 * 1080)
static const AVRational samples = {1, RATE};

struct input { const uint8_t *bytes; int size, offset; };
struct info { int width, height, duration, audio; };
typedef int (*pcm_fn)(void *, int, const float *, int);

struct movie {
    AVCodecContext *decoder;
    AVPacket **packets;
    AVFrame *pending, *current;
    struct SwsContext *scale;
    AVRational timebase;
    int64_t origin;
    int width, height, count, index, done, previous, next_pts, interval;
};

static int read_bytes(void *opaque, uint8_t *dst, int n)
{
    struct input *in = opaque;
    n = FFMIN(n, in->size - in->offset);
    if (n <= 0) return AVERROR_EOF;
    memcpy(dst, in->bytes + in->offset, n);
    in->offset += n;
    return n;
}

static int64_t seek_bytes(void *opaque, int64_t offset, int mode)
{
    struct input *in = opaque;
    mode &= ~AVSEEK_FORCE;
    if (mode == AVSEEK_SIZE) return in->size;
    if (offset > in->size || offset < -in->size) return AVERROR(EINVAL);
    if (mode == SEEK_END) offset += in->size;
    else if (mode == SEEK_CUR) offset += in->offset;
    else if (mode != SEEK_SET) return AVERROR(EINVAL);
    if (offset < 0 || offset > in->size) return AVERROR(EINVAL);
    in->offset = (int)offset;
    return offset;
}

static int deny_open(AVFormatContext *f, AVIOContext **io, const char *url,
                     int flags, AVDictionary **options)
{
    (void)f; (void)io; (void)url; (void)flags; (void)options;
    return AVERROR(EACCES);
}

static AVCodecContext *decoder(AVStream *st, int video)
{
    const AVCodecParameters *p = st->codecpar;
    const AVCodec *codec = NULL;
    if (video) {
        if (p->width < 1 || p->height < 1 || p->width > 4096 || p->height > 4096 ||
            (int64_t)p->width * p->height > MAX_PIXELS) return NULL;
        // libvpx decodes Matroska BlockAdditional alpha planes.
        if (p->codec_id == AV_CODEC_ID_VP9) codec = avcodec_find_decoder_by_name("libvpx-vp9");
        else if (p->codec_id == AV_CODEC_ID_VP8) codec = avcodec_find_decoder_by_name("libvpx");
        else if (p->codec_id != AV_CODEC_ID_H264) return NULL;
    } else {
        if (p->codec_id != AV_CODEC_ID_OPUS && p->codec_id != AV_CODEC_ID_VORBIS &&
            p->codec_id != AV_CODEC_ID_AAC && p->codec_id != AV_CODEC_ID_MP3) return NULL;
        if (p->ch_layout.nb_channels < 1 || p->ch_layout.nb_channels > 8 ||
            p->sample_rate < 8000 || p->sample_rate > 192000) return NULL;
    }
    if (!codec) codec = avcodec_find_decoder(p->codec_id);
    if (!codec) return NULL;
    AVCodecContext *ctx = avcodec_alloc_context3(codec);
    if (!ctx || avcodec_parameters_to_context(ctx, p) < 0) goto fail;
    ctx->thread_count = 2;
    ctx->max_pixels = 4096LL * 2160;
    ctx->pkt_timebase = st->time_base;
    if (avcodec_open2(ctx, codec, NULL) < 0) goto fail;
    return ctx;
fail:
    avcodec_free_context(&ctx);
    return NULL;
}

EXPORT void rp_media_close(struct movie *m)
{
    if (!m) return;
    for (int i = 0; i < m->count; i++) av_packet_free(&m->packets[i]);
    av_free(m->packets);
    avcodec_free_context(&m->decoder);
    av_frame_free(&m->pending);
    av_frame_free(&m->current);
    sws_freeContext(m->scale);
    av_free(m);
}

struct audio {
    AVCodecContext *codec;
    SwrContext *swr;
    AVChannelLayout layout;
    int rate, format;
    AVFrame *frame;
    float *out;
    int cursor;
    void *user;
    pcm_fn emit;
    int64_t origin;
};

static int convert(struct audio *a, const AVFrame *f)
{
    uint8_t *dst = (uint8_t *)a->out;
    int n = swr_convert(a->swr, &dst, 8192,
                        f ? (const uint8_t **)f->extended_data : NULL, f ? f->nb_samples : 0);
    if (n < 0 || n > LIMIT - a->cursor) return -1;
    if (n && !a->emit(a->user, a->cursor, a->out, n)) return -1;
    a->cursor += n;
    return n;
}

static int audio_packet(struct audio *a, AVPacket *pkt)
{
    if (avcodec_send_packet(a->codec, pkt) < 0) return 0;
    for (;;) {
        int result = avcodec_receive_frame(a->codec, a->frame);
        if (result == AVERROR(EAGAIN) || result == AVERROR_EOF) break;
        if (result < 0) return 0;
        AVFrame *f = a->frame;
        // The decoded format can differ from container metadata. Bind to the
        // first frame and reject midstream changes before accessing planes.
        if (!a->swr) {
            AVChannelLayout stereo = AV_CHANNEL_LAYOUT_STEREO;
            a->rate = f->sample_rate;
            a->format = f->format;
            if (a->rate < 8000 || a->rate > 192000 || f->ch_layout.nb_channels < 1 ||
                f->ch_layout.nb_channels > 8 || av_channel_layout_copy(&a->layout, &f->ch_layout) < 0 ||
                swr_alloc_set_opts2(&a->swr, &stereo, AV_SAMPLE_FMT_FLT, RATE, &a->layout,
                                    a->format, a->rate, 0, NULL) < 0 ||
                swr_init(a->swr) < 0) return 0;
        }
        if (f->sample_rate != a->rate || f->format != a->format ||
            av_channel_layout_compare(&f->ch_layout, &a->layout) != 0) return 0;
        if (f->best_effort_timestamp != AV_NOPTS_VALUE) {
            int64_t time = av_rescale_q(f->best_effort_timestamp, a->codec->pkt_timebase, samples);
            if (time < a->origin - RATE || time > a->origin + LIMIT) return 0;
            int pos = (int)FFMAX(time - a->origin, 0);
            // Allow rounding to Matroska milliseconds and resampler latency.
            if (abs(pos - a->cursor) > RATE / 200) a->cursor = pos;
        }
        if (convert(a, f) < 0) return 0;
    }
    if (!pkt && a->swr) {
        int n;
        do { n = convert(a, NULL); } while (n > 0);
        if (n < 0) return 0;
    }
    return 1;
}

// Demux once. Hold compressed video packets and at most two decoded frames.
// Times on both tracks use the same origin and the 48 kHz sample clock.
EXPORT struct movie *rp_media_open(const uint8_t *data, int size, int want_video,
                                   struct info *info, pcm_fn emit, void *user)
{
    if (size < 12 || size > MAX_BYTES) return NULL;
    const char *type = !memcmp(data, "\x1a\x45\xdf\xa3", 4) ? "matroska" :
                       !memcmp(data + 4, "ftyp", 4) ? "mov" :
                       !memcmp(data, "OggS", 4) ? "ogg" : NULL;
    if (!type) return NULL;
    const AVInputFormat *format = av_find_input_format(type);
    if (!format) return NULL;
    struct input in = {data, size, 0};
    struct audio a = {0};
    struct movie *m = av_mallocz(sizeof(*m));
    AVFormatContext *f = avformat_alloc_context();
    AVPacket *packet = av_packet_alloc();
    uint8_t *buf = av_malloc(32768);
    AVIOContext *io = buf ? avio_alloc_context(buf, 32768, 0, &in, read_bytes, NULL, seek_bytes) : NULL;
    int ok = 0, total = 0, packets = 0, v = -1, s = -1;
    if (!m || !f || !packet || !io) goto finish;
    f->pb = io;
    f->flags |= AVFMT_FLAG_CUSTOM_IO;
    f->io_open = deny_open;
    f->max_streams = 16;
    f->max_index_size = 1024 * 1024;
    if (avformat_open_input(&f, NULL, format, NULL) < 0) goto finish;
    // Container headers give dimensions and time bases. No open-ended probe.
    if (want_video) v = av_find_best_stream(f, AVMEDIA_TYPE_VIDEO, -1, -1, NULL, 0);
    s = av_find_best_stream(f, AVMEDIA_TYPE_AUDIO, -1, -1, NULL, 0);
    if (v < 0 && s < 0) goto finish;
    if (f->start_time != AV_NOPTS_VALUE) {
        if (f->start_time > 1000000000000LL || f->start_time < -1000000000000LL) goto finish;
        m->origin = av_rescale_q(f->start_time, AV_TIME_BASE_Q, samples);
    }
    if (f->duration != AV_NOPTS_VALUE && f->duration > 0) {
        if (f->duration > 120LL * AV_TIME_BASE) goto finish;
        info->duration = (int)av_rescale_q(f->duration, AV_TIME_BASE_Q, samples);
    }
    if (v >= 0) {
        AVStream *stream = f->streams[v];
        m->decoder = decoder(stream, 1);
        m->packets = av_calloc(MAX_PACKETS, sizeof(*m->packets));
        m->pending = av_frame_alloc();
        m->current = av_frame_alloc();
        if (!m->decoder || !m->packets || !m->pending || !m->current) goto finish;
        info->width = m->width = m->decoder->width;
        info->height = m->height = m->decoder->height;
        m->timebase = stream->time_base;
        AVRational fps = stream->avg_frame_rate;
        m->interval = fps.num > 0 && fps.den > 0 ?
            (int)av_rescale_q(1, av_inv_q(fps), samples) : RATE / 30;
        if (m->interval <= 0 || m->interval > RATE) m->interval = RATE / 30;
    }
    if (s >= 0) {
        a.codec = decoder(f->streams[s], 0);
        a.frame = av_frame_alloc();
        a.out = av_malloc_array(8192, 2 * sizeof(float));
        a.emit = emit;
        a.user = user;
        a.origin = m->origin;
        if (!a.codec || !a.frame || !a.out) goto finish;
    }
    for (;;) {
        int ret = av_read_frame(f, packet);
        if (ret == AVERROR_EOF) break;
        if (ret < 0 || ++packets > 32768 || packet->size < 0 ||
            packet->size > MAX_BYTES * 2 - total) goto finish;
        total += packet->size;
        if (packet->stream_index == s) {
            if (!audio_packet(&a, packet)) goto finish;
        } else if (packet->stream_index == v) {
            if (m->count >= MAX_PACKETS) goto finish;
            for (int j = 0; j < packet->side_data_elems; j++) {
                if (packet->side_data[j].size > (size_t)(MAX_BYTES * 2 - total)) goto finish;
                total += (int)packet->side_data[j].size;
            }
            int64_t pts = packet->pts == AV_NOPTS_VALUE ? m->origin + (int64_t)m->count * m->interval :
                av_rescale_q(packet->pts, m->timebase, samples);
            if (pts < m->origin - RATE || pts > m->origin + LIMIT) goto finish;
            int64_t span = packet->duration > 0 ? av_rescale_q(packet->duration, m->timebase, samples) : m->interval;
            if (span < 0 || span > LIMIT) goto finish;
            int end = (int)(pts - m->origin + span);
            info->duration = FFMAX(info->duration, end);
            AVPacket *saved = av_packet_clone(packet);
            if (!saved) goto finish;
            m->packets[m->count++] = saved;
        }
        av_packet_unref(packet);
    }
    if (s >= 0 && (!audio_packet(&a, NULL) || !a.cursor)) goto finish;
    info->audio = a.cursor > 0;
    info->duration = FFMAX(info->duration, a.cursor);
    if (info->duration <= 0 || info->duration > LIMIT || (v >= 0 && !m->count)) goto finish;
    ok = 1;
finish:
    avformat_close_input(&f);
    if (io) av_freep(&io->buffer);
    else av_free(buf);
    avio_context_free(&io);
    av_packet_free(&packet);
    avcodec_free_context(&a.codec);
    av_frame_free(&a.frame);
    swr_free(&a.swr);
    av_channel_layout_uninit(&a.layout);
    av_free(a.out);
    if (!ok) { rp_media_close(m); return NULL; }
    return m;
}

// Decode until the latest frame whose timestamp is due. Convert only that
// frame and leave the next one pending. Never decode on the OBS audio thread.
EXPORT int rp_media_frame(struct movie *m, int clock, uint8_t *dst, int size)
{
    if (!m->decoder || clock < 0 || clock > LIMIT || size != m->width * m->height * 4) return -1;
    if (clock < m->previous) {
        avcodec_flush_buffers(m->decoder);
        av_frame_unref(m->pending);
        av_frame_unref(m->current);
        m->done = m->index = m->next_pts = 0;
    }
    m->previous = clock;
    int changed = 0;
    while (!m->done) {
        if (!m->pending->data[0]) {
            int ret = avcodec_receive_frame(m->decoder, m->pending);
            if (ret == AVERROR_EOF) { m->done = 1; break; }
            if (ret == AVERROR(EAGAIN) && m->index <= m->count) {
                AVPacket *packet = m->index < m->count ? m->packets[m->index] : NULL;
                m->index++;
                if (avcodec_send_packet(m->decoder, packet) < 0) return -1;
                continue;
            }
            if (ret < 0) return -1;
            int64_t pts = m->pending->best_effort_timestamp;
            if (pts != AV_NOPTS_VALUE) {
                pts = av_rescale_q(pts, m->timebase, samples);
                if (pts < m->origin - RATE || pts > m->origin + LIMIT) return -1;
                m->next_pts = (int)(pts - m->origin);
            }
        }
        if (m->next_pts > clock && m->current->data[0]) break;
        av_frame_unref(m->current);
        av_frame_move_ref(m->current, m->pending);
        m->next_pts += m->interval;
        changed = 1;
    }
    AVFrame *f = m->current;
    if (!f->data[0] || f->width != m->width || f->height != m->height) return -1;
    if (!changed) return 0;
    m->scale = sws_getCachedContext(m->scale, m->width, m->height, f->format,
                                    m->width, m->height, AV_PIX_FMT_BGRA, SWS_BILINEAR,
                                    NULL, NULL, NULL);
    if (!m->scale) return -1;
    // Use FFmpeg-owned aligned rows, including padding for SIMD stores.
    uint8_t *planes[4] = {0};
    int strides[4] = {0};
    if (av_image_alloc(planes, strides, m->width, m->height, AV_PIX_FMT_BGRA, 64) < 0) return -1;
    int rows = sws_scale(m->scale, (const uint8_t *const *)f->data, f->linesize, 0,
                         m->height, planes, strides);
    if (rows == m->height) {
        for (int y = 0; y < rows; y++) {
            uint8_t *src = planes[0] + y * strides[0];
            memcpy(dst + y * m->width * 4, src, (size_t)m->width * 4);
        }
        if (av_pix_fmt_desc_get(f->format)->flags & AV_PIX_FMT_FLAG_ALPHA) {
            for (int i = 0; i < size; i += 4)
                for (int j = 0; j < 3; j++) dst[i+j] = (uint8_t)((dst[i+j]*dst[i+3]+127)/255);
        }
    }
    av_freep(&planes[0]);
    return rows == m->height ? 1 : -1;
}

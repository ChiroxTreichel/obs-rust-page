#!/usr/bin/env bash
# Synthetic A/V sync test. One switch at 0.6 seconds, two non-musical pulses.
set -eu
cd "$(dirname "$0")"
generate() {
    local name=$1
    shift
    ffmpeg -loglevel error -y -f lavfi -i "color=c=red:s=96x64:r=25:d=0.6[r];color=c=blue:s=96x64:r=25:d=0.6[b];[r][b]concat=n=2:v=1:a=0,format=yuva420p,drawbox=x=48:y=0:w=48:h=64:color=black@0:t=fill:replace=1" \
      -f lavfi -i "aevalsrc=0.18*sin(2*PI*997*t)*between(t\\,0.12\\,0.48)|0.18*sin(2*PI*997*t)*between(t\\,0.72\\,1.08):s=48000:d=1.2" \
      -map 0:v -map 1:a -threads 2 "$@" "$name"
}
generate pulse.webm -c:v libvpx-vp9 -pix_fmt yuva420p -auto-alt-ref 0 -c:a libopus
generate pulse.mp4 -c:v libx264 -pix_fmt yuv420p -c:a aac

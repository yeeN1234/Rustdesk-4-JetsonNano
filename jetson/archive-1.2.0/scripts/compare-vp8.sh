#!/bin/bash
set -eu
export LC_ALL=C
source_args=(videotestsrc pattern=ball num-buffers=300 '!' 'video/x-raw,format=I420,width=1280,height=720,framerate=30/1' '!')
for mode in software hardware; do
    case "$mode" in
        software) encoder=(vp8enc deadline=1 threads=4 target-bitrate=2000000 keyframe-max-dist=60) ;;
        hardware) encoder=(nvvidconv '!' 'video/x-raw(memory:NVMM),format=I420' '!' nvv4l2vp8enc bitrate=2000000 iframeinterval=60) ;;
    esac
    TIMEFORMAT="$mode elapsed=%3R user=%3U sys=%3S"
    time gst-launch-1.0 -q "${source_args[@]}" "${encoder[@]}" '!' fakesink sync=false
done

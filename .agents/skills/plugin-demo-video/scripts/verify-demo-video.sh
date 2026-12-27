#!/usr/bin/env bash
# Verify a rendered plugin demo video and extract sample frames for inspection.
# Usage: verify-demo-video.sh <video.mp4> [outdir]
set -euo pipefail

MP4="${1:?usage: verify-demo-video.sh <video.mp4> [outdir]}"
OUT_DIR="${2:-/tmp/opencode/demo-video/verify}"
[ -f "$MP4" ] || { echo "missing video: $MP4" >&2; exit 1; }
mkdir -p "$OUT_DIR"

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

# 1. Container / stream metadata
ffprobe -v error -show_entries format=duration,size:stream=codec_name,profile,width,height,pix_fmt,r_frame_rate,nb_frames,bit_rate \
  -of json "$MP4" > "$OUT_DIR/ffprobe.json"
codec=$(ffprobe -v error -select_streams v:0 -show_entries stream=codec_name -of csv=p=0 "$MP4")
profile=$(ffprobe -v error -select_streams v:0 -show_entries stream=profile -of csv=p=0 "$MP4")
w=$(ffprobe -v error -select_streams v:0 -show_entries stream=width -of csv=p=0 "$MP4")
h=$(ffprobe -v error -select_streams v:0 -show_entries stream=height -of csv=p=0 "$MP4")
pix=$(ffprobe -v error -select_streams v:0 -show_entries stream=pix_fmt -of csv=p=0 "$MP4")
fps=$(ffprobe -v error -select_streams v:0 -show_entries stream=r_frame_rate -of csv=p=0 "$MP4")
dur=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$MP4")
size=$(stat -c %s "$MP4")
audio=$(ffprobe -v error -select_streams a -show_entries stream=index -of csv=p=0 "$MP4")

[ "$codec" = "h264" ] || fail "codec is $codec, expected h264"
[ "$profile" = "High" ] || fail "profile is $profile, expected High"
[ "$w" = "1920" ] && [ "$h" = "1080" ] || fail "size is ${w}x${h}, expected 1920x1080"
[ "$pix" = "yuv420p" ] || fail "pix_fmt is $pix, expected yuv420p"
[ "$fps" = "30/1" ] || fail "fps is $fps, expected 30/1"
[ -z "$audio" ] || fail "audio stream present; demo videos are silent"
ok "h264 High 1920x1080 yuv420p 30 fps, ${dur}s, ${size} bytes, no audio"

# 2. Full decode must be clean
decode_err=$(ffmpeg -v error -i "$MP4" -f null - 2>&1 >/dev/null || true)
[ -z "$decode_err" ] || fail "decode errors: $decode_err"
ok "full decode clean"

# 3. Faststart: moov atom before mdat
python3 - "$MP4" <<'PY' || exit 1
import struct, sys
f = open(sys.argv[1], 'rb')
pos = 0
boxes = []
while True:
    hdr = f.read(8)
    if len(hdr) < 8:
        break
    size, typ = struct.unpack('>I4s', hdr)
    if size == 1:
        size = struct.unpack('>Q', f.read(8))[0]
    elif size == 0:
        break
    boxes.append((typ.decode('latin1'), pos, size))
    pos += size
    f.seek(pos)
names = [b[0] for b in boxes]
if 'moov' not in names or 'mdat' not in names:
    sys.exit('missing moov/mdat atom')
if names.index('moov') > names.index('mdat'):
    sys.exit('moov comes after mdat (not faststart)')
print('ok: faststart ' + ', '.join(f'{n}@{p}' for n, p, _ in boxes[:4]))
PY

# 4. No black segments
black=$(ffmpeg -v info -i "$MP4" -vf "blackdetect=d=0.1:pix_th=0.02" -an -f null - 2>&1 | grep -c "black_start" || true)
[ "$black" -eq 0 ] || fail "blackdetect found $black black segments"
ok "no black segments"

# 5. Extract evenly spaced sample frames for visual inspection
python3 - "$MP4" "$OUT_DIR" <<'PY'
import subprocess, sys, json, pathlib
mp4, out = sys.argv[1], pathlib.Path(sys.argv[2])
dur = float(subprocess.check_output(['ffprobe','-v','error','-show_entries','format=duration','-of','csv=p=0',mp4]).strip())
n = 12
for i in range(n):
    t = dur * (i + 0.5) / n
    dst = out / f'f_{t:05.2f}.png'
    subprocess.run(['ffmpeg','-y','-v','error','-ss',f'{t:.3f}','-i',mp4,'-frames:v','1',str(dst)], check=True)
print(f'ok: extracted {n} sample frames ({dur/n:.1f}s apart) into {out}')
PY

"""Render Rust simulation samples in one world coordinate system. Requires Pillow."""
import csv
import io
import json
import math
import subprocess
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

OUT = Path("docs/evidence/park-drive")
OUT.mkdir(parents=True, exist_ok=True)
COLORS = {"FF": "#78e1ff", "FR": "#ff906b", "AWD": "#cefa69"}
LABELS = ["Front drive", "Rear drive", "All-wheel drive"]
S = 2


def font(size, bold=False):
    for filename in (["arialbd.ttf", "DejaVuSans-Bold.ttf"] if bold else
                     ["arial.ttf", "DejaVuSans.ttf"]):
        try:
            return ImageFont.truetype(filename, size * S)
        except OSError:
            continue
    return ImageFont.load_default(size=size * S)


def point(x, y):
    return (int((60 + 9*x)*S), int((510 - 9*y)*S))


def frame(tracks, index):
    canvas = Image.new("RGB", (960*S, 620*S), "#10141e")
    draw = ImageDraw.Draw(canvas)

    def text(x, y, s, size, color="#f7f8ff", bold=False):
        draw.text((x*S, y*S), s, fill=color, font=font(size, bold))

    text(32, 21, "PARK DRIVE    /    Power-on corner", 27, bold=True)
    text(32, 64, "Same chassis    ·    16 m/s entry    ·    11.2% left lock    ·    Full throttle    ·    Open differential", 16, "#c5cee0")
    text(697, 24, f"{index/20:4.2f} s", 26, "#cefa69", True)
    for x in range(0, 100, 10):
        draw.line([point(x, -3), point(x, 44)], fill="#232b3c", width=S)
        text(51+x*9, 586, f"{x} m", 13, "#93a5ba")
    for y in range(0, 50, 10):
        draw.line([point(-2, y), point(98, y)], fill="#232b3c", width=S)
    # Fixed reference bend. Road and grid use the same scale as the Rust paths.
    r = 109
    for offset, width, color in [(0, 92, "#30394a"), (-5.0, 2, "#626f83"), (5.0, 2, "#626f83")]:
        arc = [point((r+offset)*math.sin(i/100), r-(r+offset)*math.cos(i/100)) for i in range(102)]
        draw.line(arc, fill=color, width=width*S, joint="curve")
    for j, (drive, color) in enumerate(COLORS.items()):
        x = 32+j*154
        text(x, 114, drive, 29, color, True)
        text(x, 150, LABELS[j], 16)
        row = tracks[drive][index]
        text(x, 177, f"{row['rate']:.2f} rad/s", 20, color, True)
        text(x, 204, f"{row['speed']*3.6:.1f} km/h", 16, "#d5dbe7")
        pts = [point(p["x"], p["y"]) for p in tracks[drive][:index+1]]
        if len(pts) > 1:
            draw.line(pts, fill=color, width=4*S, joint="curve")
        a = row["yaw"]
        def local(u, v):
            return point(row["x"]+u*math.cos(a)-v*math.sin(a),
                         row["y"]+u*math.sin(a)+v*math.cos(a))
        draw.polygon([local(u,v) for u,v in [(-1,-1.1),(2.4,-1.1),(3.6,0),(2.4,1.1),(-1,1.1)]],
                     fill=color, outline="#111826", width=2*S)
        draw.polygon([local(u,v) for u,v in [(.5,-.7),(1.6,-.55),(1.6,.55),(.5,.7)]],fill="#192434")
    text(32, 256, "Yaw rate  /  forward speed", 14, "#90a3bc")
    return canvas.resize((960,620), Image.Resampling.LANCZOS)


def main():
    raw = subprocess.check_output(["cargo", "run", "--quiet", "--locked", "--example", "corner"], text=True)
    tracks = {key: [] for key in COLORS}
    for row in csv.DictReader(io.StringIO(raw)):
        drive = row.pop("drive")
        tracks[drive].append({k: float(v) for k, v in row.items()})
    assert all(len(rows) == 81 for rows in tracks.values())
    rates = {key: rows[30]["rate"] for key, rows in tracks.items()}
    assert rates["FF"] < rates["AWD"] < rates["FR"]
    frames = [frame(tracks, i) for i in range(81)]
    path = OUT / "corner.gif"
    frames[0].save(path, save_all=True, append_images=frames[1:],
                   duration=[50]*80+[1500], loop=0, disposal=2)
    with Image.open(path) as gif:
        assert gif.n_frames == 81 and gif.size == (960,620)
    summary = {"yaw_rad_s_at_1.5s": rates, "seconds": 4, "frames": len(frames),
               "final": {key: rows[-1] for key, rows in tracks.items()}}
    print(summary)
    (OUT / "corner.json").write_text(json.dumps(summary, indent=2)+"\n", encoding="utf8")


if __name__ == "__main__":
    main()

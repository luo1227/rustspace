"""RustSpace trailer. All motion uses the real, isolated desktop capture sequence."""

import functools
import math
import pathlib
import subprocess
import sys

import imageio_ffmpeg
import numpy as np
import qrcode
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, FPS = 1920, 1080, 30
D = pathlib.Path(".work")
mint = "#80f6cc"
lime = "#cdf888"
cyan = "#00be9e"
ink = "#092f2b"


def restrict(v, a=0, b=1):
    return min(b, max(a, v))


def ease(t):
    return 1 - (1 - restrict(t)) ** 4


def smooth(t):
    t = restrict(t)
    return t * t * (3 - 2 * t)


def color(s):
    return tuple(bytes.fromhex(s[1:]))


@functools.lru_cache(None)
def font(kind, sz):
    names = {
        "en": ("Avenir Next", 2),
        "heavy": ("Avenir Next", 8),
        "zh": ("Hiragino Sans GB", 2),
        "regular": ("Hiragino Sans GB", 0),
        "mono": ("SFNSMono", 0),
    }
    name, i = names[kind]
    return ImageFont.truetype(
        "/System/Library/Fonts/" + name + "." + ("ttf" if kind == "mono" else "ttc"),
        sz,
        index=i,
    )


def text(d, p, s, sz, fg, kind="zh", anchor="lm"):
    d.text(p, s, fill=fg, font=font(kind, sz), anchor=anchor)


@functools.lru_cache(None)
def bg(light):
    a, b, c = (
        ("#e4f7ee", "#b5eee5", "#fafdf3")
        if light
        else ("#062922", "#164b43", "#071c20")
    )
    y, x = np.mgrid[:H:4, :W:4]
    x = x / W
    y = y / H
    arr = (
        np.array(color(a), float)
        + np.exp(-((x - 0.73) ** 2 * 5 + (y - 0.26) ** 2 * 1.8))[..., None]
        * (np.array(color(b)) - np.array(color(a)))
        + np.exp(-((x - 0.1) ** 2 * 4 + (y - 0.97) ** 2 * 3))[..., None]
        * (np.array(color(c)) - np.array(color(a)))
    )
    im = Image.fromarray(arr.clip(0, 255).astype("uint8")).resize(
        (W, H), Image.Resampling.BICUBIC
    )
    d = ImageDraw.Draw(im, "RGBA")
    for x in range(20, W, 40):
        for y in range(20, H, 40):
            if x > 580:
                d.ellipse(
                    (x - 1, y - 1, x + 1, y + 1),
                    fill=(2, 87, 75, 35) if light else (125, 255, 215, 32),
                )
    for r in [408, 452, 586, 637, 704]:
        d.ellipse(
            (1435 - r, 510 - r, 1435 + r, 510 + r),
            outline=(0, 90, 77, 22) if light else (161, 255, 228, 26),
            width=2,
        )
    return im


@functools.lru_cache(None)
def icon(sz):
    return (
        Image.open("assets/icon.png")
        .convert("RGBA")
        .resize((sz, sz), Image.Resampling.LANCZOS)
    )


def brand(im, lit=False):
    im.paste(icon(68), (80, 49), icon(68))
    d = ImageDraw.Draw(im)
    text(d, (158, 86), "RustSpace", 38, ink if lit else "#ffffff", "heavy")


def cube(im, t):
    d = ImageDraw.Draw(im, "RGBA")
    x = 1435
    y = 495 + 12 * math.sin(2.2 * t)
    w = 335
    for j in range(3):
        rot = (t * 20 + 120 * j) % 360
        r = [452, 586, 408][j]
        d.arc(
            (x - r, 510 - r, x + r, 510 + r),
            rot,
            rot + 23,
            fill=(128, 246, 204, 110),
            width=3,
        )
        a = math.radians(rot + 23)
        cx = x + r * math.cos(a)
        cy = 510 + r * math.sin(a)
        d.ellipse((cx - 6, cy - 6, cx + 6, cy + 6), fill=mint)
    for k in range(2, -1, -1):
        dt = t - 0.13 * (2 - k)
        enter = ease(dt / 0.85)
        space = 120 + 48 * math.sin(t * 1.4) ** 2
        q = y + (k - 1) * space + (1 - enter) * 650
        col = ["#afffdc", "#60e8bd", "#22b598"][k]
        a = (x - w, q)
        b = (x, q - 166)
        c = (x + w, q)
        e = (x, q + 166)
        off = lambda P: (P[0], P[1] + 74)
        for points, paint in [
            ([a, e, off(e), off(a)], ["#31bf9f", "#179e8c", "#097767"][k]),
            ([e, c, off(c), off(e)], ["#178a77", "#10695a", "#0a554d"][k]),
            ([a, b, c, e], col),
        ]:
            d.polygon(points, fill=paint)
            d.line(
                points + [points[0]], fill=(233, 255, 255, 160), width=3, joint="curve"
            )
        if k == 0:
            for n in range(5):
                left = x - 159 + n * 57
                top = q - 8 + (n - 2) * 28
                amt = (45 + 29 * n) * ease((t - 0.4 - n * 0.09) / 0.6)
                d.polygon(
                    [
                        (left, top),
                        (left + 32, top + 16),
                        (left + 32 + amt, top + 16 - amt * 0.49),
                        (left + amt, top - amt * 0.49),
                    ],
                    fill="#087262",
                )
        for j in range(3):
            cx = x + 221 + j * 24
            cy = q + 91 - j * 12
            d.ellipse(
                (cx - 5, cy - 5, cx + 5, cy + 5),
                fill=lime if j == int(t * 4) % 3 else mint,
            )


def badge(d, x, y, msg, lit):
    c = "#087463" if lit else mint
    d.rounded_rectangle((x, y - 16, x + 9, y + 16), 5, fill=c)
    text(d, (x + 30, y), msg, 24, c, "en")


def opening(t, end=False):
    im = bg(False).copy()
    d = ImageDraw.Draw(im)
    cube(im, t)
    offset = int((1 - ease(t / 0.85)) * -240)
    badge(d, 99 + offset, 237, "v0.3.1    /    macOS     Windows     Linux", False)
    text(d, (92 + offset, 382), "RustSpace", 142, "white", "heavy")
    text(
        d,
        (102 + offset, 544),
        "给下一个项目留点空间。" if end else "边扫描，边看占用。",
        68,
        mint,
    )
    if not end:
        text(
            d,
            (103 + offset, 662),
            "看清 Rust 项目里的每个构建文件。",
            39,
            "#d3e8de",
            "regular",
        )
        for i, (v, w) in enumerate([("target", 164), ("Cargo", 161), ("Rustup", 182)]):
            u = ease((t - 0.6 - i * 0.14) / 0.6)
            if not u:
                continue
            x = 103 + i * 193
            y = 823 + int(66 * (1 - u))
            d.rounded_rectangle(
                (x, y - 36, x + w, y + 36), 36, outline="#66978c", width=2
            )
            text(d, (x + w // 2, y + 1), v, 31, "white", "en", "mm")
    else:
        qr = qrimg()
        im.paste(qr, (105, 680))
        text(d, (340, 734), "下载桌面版", 43, "white")
        text(d, (340, 820), "github.com/luo1227/rustspace", 36, lime, "en")
    return im


@functools.lru_cache(None)
def qrimg():
    q = qrcode.QRCode(border=3, box_size=5)
    q.add_data("https://github.com/luo1227/rustspace/releases/latest")
    q.make(fit=True)
    return q.make_image(fill_color="#092f2b", back_color="white").convert("RGB")


@functools.lru_cache(6)
def source(name, frame=15):
    p = D / "frames" / f"{name}-{frame:02}.png"
    return Image.open(p).convert("RGB")


def panel(im, name, at, zoom, center, entry, mouse):
    sw = 1216
    sh = 825
    x = 633 + int(430 * (1 - entry))
    y = 132

    base = source(name, int(restrict(at * 30, 0, 15)))
    bw, bh = base.size
    w = bw / zoom
    h = w * sh / sw
    cx = restrict(bw * center[0] - w / 2, 0, bw - w)
    cy = restrict(bh * center[1] - h / 2, 0, bh - h)
    app = base.resize(
        (sw, sh),
        Image.Resampling.BICUBIC,
        box=(cx, cy, min(cx + w, bw), min(cy + h, bh)),
    )
    mask, shadow = plates()
    im.paste(shadow, (x - 70, y - 52), shadow)
    im.paste(app, (x, y), mask)
    d = ImageDraw.Draw(im, "RGBA")
    d.rounded_rectangle(
        (x, y, x + sw - 1, y + sh - 1), 28, outline=(255, 255, 255, 100), width=2
    )
    if not mouse:
        return
    px, py, lag = mouse
    prog = ease((lag + 0.87) / 0.7)

    a = x + (px * bw - cx) / w * sw + int(109 * (1 - prog))
    b = y + (py * bh - cy) / h * sh + int(83 * (1 - prog))
    if not (x < a < x + sw and y < b < y + sh):
        return
    r = 25 + int(42 * restrict(lag / 0.35))
    d.ellipse(
        (a - r, b - r, a + r, b + r),
        fill=(0, 174, 135, 37),
        outline=(0, 162, 128, round(240 * (1 - restrict(lag / 0.35)))),
        width=4,
    )
    pts = [
        (a, b),
        (a + 3, b + 42),
        (a + 14, b + 32),
        (a + 23, b + 49),
        (a + 32, b + 44),
        (a + 23, b + 28),
        (a + 38, b + 25),
    ]
    d.polygon(pts, fill=ink)
    d.line(pts + [pts[0]], fill="white", width=3, joint="curve")


@functools.lru_cache(None)
def plates():
    mask = Image.new("L", (1216, 825))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, 1215, 824), 28, fill=255)
    shadow = Image.new("RGBA", (1356, 965))
    ImageDraw.Draw(shadow).rounded_rectangle(
        (70, 70, 1285, 894), 28, fill=(0, 25, 21, 134)
    )
    return mask, shadow.filter(ImageFilter.GaussianBlur(24))


# Times are in seconds. Pointer positions are fractions of the original UI viewport.
chapters = [
    (
        4, "LIVE SCAN", "边扫描", "边看排行",
        ["每完成一个项目，", "占用排行就更新。"],
        "7.86 ms", "本机 CLI 首条结果中位数",
        [(i * 0.7, f"scan{i}", None) for i in range(8)] + [(5.7, "projects", None)],
    ),
    (
        11, "PROJECT", "打开项目", "看清占用",
        ["从构建目录，", "一路看到单个文件。"],
        "15.60 GiB", "atlas-studio 构建占用",
        [(0, "projects", None), (1.3, "detail", (0.945, 0.334))],
    ),
    (
        16, "FILE DETAILS", "文件明细", "按大小排",
        ["名称、路径和字节数，", "还有清理前的提醒。"],
        "6", "个示例文件",
        [(0, "detail", None), (1.1, "outputs", (0.811, 0.158))],
    ),
    (
        21, "SEARCH", "搜一下", "找出视频",
        ["输入 mp4，分清成片、", "文档素材和临时预览。"],
        "3", "个匹配的视频",
        [(0, "outputs", None), (1.1, "search-m", (0.37, 0.24)),
         (1.48, "search-p", None), (1.86, "search-4", None)],
    ),
    (
        26, "SINGLE FILE", "只删一个", "临时预览",
        ["核对完整路径和大小。", "永久删除无法撤销。"],
        "4.50 MiB", "preview.mp4",
        [(0, "search-4", None), (1.55, "confirm-file", (0.929, 0.568))],
    ),
    (
        32, "RESULT", "成片和素材", "都还在",
        ["只移除选中的文件，", "其余内容原样保留。"],
        "2", "个视频保留",
        [(0, "confirm-file", None), (0.95, "removed", (0.666, 0.587))],
    ),
    (
        36, "PROTECTION", "明天还用？", "加白名单",
        ["保护常用项目，", "下次接着编译。"],
        "02", "个项目受保护",
        [(0, "detail", None), (1.2, "protected", (0.913, 0.157)), (2.65, "whitelist", (0.09, 0.49))],
    ),
    (
        40, "CLEANUP POLICY", "闲置构建", "分级清理",
        ["先查看预计回收量。", "自动清理默认关闭。"],
        "5.30 GiB", "剩余 3 个项目预计回收",
        [(0, "policy", None), (1.35, "plan", (0.83, 0.689))],
    ),
]
cuts = [c[0] for c in chapters] + [44, 50, 58, 66]
length = 72


def footer(d, t, lit, note):
    muted = "#386660" if lit else "#c3e0d8"
    d.line((82, 1005, 1846, 1005), fill=(120, 171, 155, 110), width=2)
    d.line(
        (82, 1005, 82 + int(1764 * t / length), 1005),
        fill="#007760" if lit else mint,
        width=4,
    )
    text(d, (82, 1038), "RustSpace     /     v0.3.1", 23, muted, "en")
    text(d, (1844, 1038), note, 22, muted, "regular", "rm")


def chapter(n, t):
    start, tag, title1, title2, lines, metric, caption, seq = chapters[n]
    u = t - start
    lit = n % 2 == 1
    im = bg(lit).copy()
    d = ImageDraw.Draw(im, "RGBA")
    brand(im, lit)
    fg = ink if lit else "#f7fffa"
    accent = "#007760" if lit else mint
    muted = "#386660" if lit else "#c3e0d8"
    entry = ease(u / 0.64)
    x = 80 - int(140 * (1 - ease(u / 0.54)))
    badge(d, x, 237, f"{n + 1:02}    /    {tag}", lit)
    text(d, (x - 4, 360), title1, 81, fg)
    text(d, (x - 4, 469), title2, 81, accent)
    for i, line in enumerate(lines):
        text(
            d,
            (x, 605 + 57 * i + int(40 * (1 - ease((u - 0.13) / 0.58)))),
            line,
            36,
            muted,
            "regular",
        )
    show_at = {2: 1.4, 3: 2.0, 4: 1.5, 5: 1.2, 6: 1.4, 7: 1.5}.get(n, 0.25)
    if u > show_at:
        y = 808 + int(70 * (1 - ease((u - show_at) / 0.58)))
        text(d, (x, y), metric, 65, fg, "heavy")
        text(
            d,
            (x + 2, y + 72),
            caption,
            28,
            accent,
            "en" if n == 4 else "regular",
        )
    footer(d, t, lit, "界面使用演示数据   /   首条延迟实测于 macOS，62 个项目" if n == 0 else "演示数据")
    delay, name, _ = next(item for item in reversed(seq) if item[0] <= u)
    mouse = next(
        ((pos[0], pos[1], u - dt) for dt, _, pos in seq if pos and -0.87 < u - dt < 0),
        None,
    )
    zoom = 1.0
    center = (0.5, 0.5)
    if name in ["detail", "protected"]:
        zoom = 1.23
        center = (0.6, 0.40)
    if name.startswith("scan") or name == "projects":
        zoom, center = 1.23, (0.60, 0.40)
    if name in ["outputs", "removed"] or name.startswith("search-"):
        zoom, center = 1.23, (0.60, 0.40)
    if name == "confirm-file":
        zoom, center = 1.65, (0.50, 0.50)
    if name == "policy":
        center = (0.5, 0.4)
    panel(im, name, u - delay if delay else 1, zoom, center, entry, mouse)
    return im


def stack(t):
    u = t - 44
    im = bg(False).copy()
    cube(im, u)
    d = ImageDraw.Draw(im, "RGBA")
    brand(im)
    badge(d, 88, 222, "09    /    TECHNOLOGY", False)
    text(d, (82, 345), "用 Rust 构建", 92, "white")
    text(d, (86, 464), "桌面与命令行共享扫描和清理逻辑。", 39, mint, "regular")
    for i, (name, desc) in enumerate(
        [
            ("Rust", "扫描磁盘，按规则清理"),
            ("CPUI", "绘制原生桌面窗口"),
            ("CPUI Material", "提供主题与交互组件"),
        ]
    ):
        k = ease((u - 0.27 - i * 0.39) / 0.65)
        if not k:
            continue
        y = 612 + 118 * i
        x = 89 - int(180 * (1 - k))
        d.line((x, y - 58, x + 850, y - 58), fill="#397260", width=2)
        text(d, (x, y), name, 44, lime, "heavy")
        text(d, (x + 373, y), desc, 36, "white", "regular")
    footer(d, t, False, "原生桌面应用   /   无需另装运行时")
    return im


def agent(t):
    u = t - 50
    im = bg(True).copy()
    brand(im, True)
    d = ImageDraw.Draw(im, "RGBA")
    badge(d, 88, 224, "10    /    AGENT TOOLS", True)
    text(d, (82, 360), "让 AI 帮你", 81, ink)
    text(d, (82, 468), "检查项目产物", 81, "#007760")
    text(d, (89, 620), "让它按路径和类型筛选。", 37, ink, "regular")
    text(d, (89, 697), "MCP 默认只读。", 37, ink, "regular")
    text(d, (89, 857), "CLI   /   MCP   /   Skill", 44, "#007760", "heavy")
    x = 757 + int(1120 * (1 - ease(u / 0.5)))
    d.rounded_rectangle((x, 183, x + 1080, 919), 40, fill=ink)
    for i, col in enumerate([mint, lime, "#54988b"]):
        d.ellipse((x + 52 + i * 34, 229, x + 70 + i * 34, 247), fill=col)
    text(d, (x + 1010, 239), "RustSpace   /   MCP", 27, mint, "en", "rm")
    d.line((x + 46, 284, x + 1030, 284), fill="#397260", width=2)
    text(d, (x + 57, 357), "“ 帮我查查项目里的视频，先别删。 ”", 40, "white")
    for i, (key, desc) in enumerate(
        [
            ("rustspace_scan", "找到 atlas-studio"),
            ("rustspace_files", "筛选视频，确认所在目录和大小"),
            ("rustspace_delete_file", "默认未启用，未执行删除"),
        ]
    ):
        k = ease((u - 0.95 - i * 1.6) / 0.55)
        if not k:
            continue
        y = 487 + i * 149 + int((1 - k) * 42)
        text(d, (x + 60, y), f"0{i + 1}", 27, "#adddce", "mono")
        text(d, (x + 147, y), key, 39, lime if i == 2 else mint, "mono")
        text(d, (x + 147, y + 58), desc, 34, "white", "regular")
    footer(d, t, True, "调用示例   /   演示数据")
    return im


def footprint(t):
    u = t - 58
    im = bg(True).copy()
    d = ImageDraw.Draw(im, "RGBA")
    brand(im, True)
    badge(d, 91, 206, "11    /    FOOTPRINT", True)
    text(d, (82, 324), "小工具，一个文件就够了。", 83, ink)
    text(d, (90, 454), "桌面版文件大小", 37, "#007760")
    for i, (os, sz) in enumerate(
        [("macOS   arm64", 6.42), ("Windows   x64", 6.71), ("Linux   x64", 10.13)]
    ):
        k = ease((u - 0.22 - i * 0.18) / 1.15)
        y = 562 + i * 137
        text(d, (92, y), os, 40, ink, "en")
        text(d, (897, y), f"{sz:.2f} MiB", 44, ink, "heavy", "rm")
        d.rounded_rectangle((92, y + 42, 897, y + 59), 9, fill="#c2e2d5")
        if k > 0:
            d.rounded_rectangle(
                (92, y + 42, 93 + int(803 * sz * k / 11), y + 59), 9, fill="#00816a"
            )
    x = 991 + int(970 * (1 - ease((u - 0.68) / 0.78)))
    d.rounded_rectangle((x, 427, x + 850, 929), 46, fill=ink)
    text(d, (x + 53, 508), "CLI 流式扫描 · 62 个项目", 43, "white")
    text(d, (x + 49, 653), "6.36", 147, mint, "heavy")
    text(d, (x + 433, 676), "MiB", 72, mint, "en")
    text(d, (x + 55, 773), "扫描进程峰值物理内存", 40, "white")
    text(d, (x + 55, 855), "限量并发，分批返回结果。", 32, "#c3e0d8", "regular")
    footer(
        d,
        t,
        True,
        "CLI 实测   /   Apple M5  ·  每 5 ms 采样  ·  3 轮峰值中位数  ·  不含 GUI 及子进程",
    )
    return im


def frame(t):
    if t < 4:
        im = opening(t)
    elif t >= 66:
        im = opening(t - 66, True)
    elif t >= 58:
        im = footprint(t)
    elif t >= 50:
        im = agent(t)
    elif t >= 44:
        im = stack(t)
    else:
        im = chapter(max(i for i, c in enumerate(chapters) if c[0] <= t), t)
    d = ImageDraw.Draw(im)
    for s in cuts:
        if abs(t - s) < 0.26:
            k = (t - s + 0.26) / 0.52
            for i, c in enumerate(["#0a7e70", mint]):
                x = int(-240 + 2380 * smooth(k * 2 - i * 0.1))
                left = int(-350 + 2450 * smooth((k - 0.49) * 2 - i * 0.07))
                d.polygon([(left, 0), (x, 0), (x + 220, H), (left + 220, H)], fill=c)
    if t < 0.3 or t > length - 0.6:
        im = Image.blend(
            Image.new("RGB", (W, H), ink),
            im,
            min(smooth(t / 0.3), smooth((length - t) / 0.6)),
        )
    return im


if __name__ == "__main__":
    if "preview" in sys.argv:
        for t in (2, 5, 7.5, 10, 12, 14, 18, 22, 24, 27, 29, 34, 37.8, 39.2, 42.8, 47, 56, 63, 69):
            frame(t).resize((960, 540)).save(D / f"preview-{t}.png")
        sys.exit()
    dest = pathlib.Path("docs/media/RustSpace.mp4")
    cmd = [
        imageio_ffmpeg.get_ffmpeg_exe(),
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        "1920x1080",
        "-r",
        str(FPS),
        "-i",
        "-",
        "-i",
        str(D / "score.wav"),
        "-c:v",
        "libx264",
        "-crf",
        "16",
        "-preset",
        "fast",
        "-threads",
        "6",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
        "-metadata",
        "title=RustSpace v0.3.1 · Rust 项目磁盘管理",
        str(D / dest.name),
    ]
    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
    for j in range(FPS * length):
        proc.stdin.write(frame(j / FPS).tobytes())
        if j % 150 == 0:
            print(f"{j // 30} s", flush=True)
    proc.stdin.close()
    if proc.wait():
        raise SystemExit("Encoding failed")
    (D / dest.name).replace(dest)
    frame(2).save("docs/images/cover.png")
    # Full-length muted version for Markdown renderers without inline video.
    subprocess.run(
        [
            imageio_ffmpeg.get_ffmpeg_exe(),
            "-loglevel",
            "error",
            "-y",
            "-i",
            str(dest),
            "-an",
            "-vf",
            "fps=8,scale=960:540:flags=lanczos",
            "-c:v",
            "libwebp_anim",
            "-quality",
            "78",
            "-loop",
            "0",
            str(dest.with_suffix(".webp")),
        ],
        check=True,
    )

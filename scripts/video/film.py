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
    badge(d, 99 + offset, 237, "v0.3.0    /    macOS     Windows     Linux", False)
    text(d, (92 + offset, 382), "RustSpace", 142, "white", "heavy")
    text(
        d,
        (102 + offset, 544),
        "给下一个项目留点空间。" if end else "哪个项目最占空间？",
        68,
        mint,
    )
    if not end:
        text(
            d,
            (103 + offset, 662),
            "看清 Rust 构建占用，再决定清什么。",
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
        4,
        "INVENTORY",
        "先看",
        "占用排行",
        ["构建、缓存、工具链", "分开统计。"],
        "55.90 GiB",
        "示例总占用",
        [(0, "overview", None), (3.3, "projects", (0.902, 0.495))],
    ),
    (
        9,
        "BUILD FILES",
        "展开项目",
        "查看明细",
        ["增量、调试、发布，", "清理前先看回收量。"],
        "15.60 GiB",
        "atlas-studio",
        [(0, "projects", None), (1.25, "detail", (0.945, 0.334))],
    ),
    (
        14,
        "PROTECTION",
        "明天还用？",
        "加白名单",
        ["为常用项目保留构建，", "下次接着编译。"],
        "02",
        "个项目受保护",
        [
            (0, "detail", None),
            (1.25, "protected", (0.913, 0.157)),
            (3.15, "whitelist", (0.09, 0.49)),
        ],
    ),
    (
        19,
        "PRESETS",
        "三套预设",
        "按需微调",
        ["保守、均衡、积极，", "按闲置天数分级清理。"],
        "7 / 15 / 30",
        "均衡策略的天数",
        [(0, "gentle", None), (2.2, "policy", (0.59, 0.173))],
    ),
    (
        25,
        "PREVIEW",
        "核对清单",
        "再确认",
        ["白名单项目已跳过。", "自动清理默认关闭。"],
        "5.30 GiB",
        "剩余 3 项预计回收",
        [(0, "policy", None), (1.3, "plan", (0.83, 0.689))],
    ),
    (
        29,
        "SHARED STORAGE",
        "全局缓存",
        "与工具链",
        ["单独管理，手动确认。", "默认工具链受保护。"],
        "Cargo",
        "+ Rustup",
        [(0, "cargo", None), (2.45, "rustup", (0.097, 0.35))],
    ),
    (
        34,
        "LANGUAGE & UPDATES",
        "中英界面",
        "随时切换",
        ["更新前校验签名和摘要。", "自动更新默认关闭。"],
        "v0.3.0",
        "单文件更新",
        [
            (0, "settings", None),
            (1.65, "settings-en", (0.92, 0.137)),
            (4.55, "settings", (0.842, 0.137)),
        ],
    ),
    (
        40,
        "APPEARANCE",
        "选个颜色",
        "换种心情",
        ["明暗模式和强调色", "都能跟随系统。"],
        "15 + 1",
        "预设与自定义颜色",
        [
            (0, "settings", None),
            (0.88, "violet", (0.823, 0.691)),
            (1.9, "dark", (0.594, 0.472)),
            (2.8, "night", (0.09, 0.120)),
        ],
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
    text(d, (82, 1038), "RustSpace     /     v0.3.0", 23, muted, "en")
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
    show_at = {2: 1.4, 3: 2.4, 4: 1.5}.get(n, 0.25)
    if u > show_at:
        y = 808 + int(70 * (1 - ease((u - show_at) / 0.58)))
        text(d, (x, y), metric, 65, fg, "heavy")
        text(
            d,
            (x + 2, y + 72),
            caption,
            32 if n == 5 else 28,
            accent,
            "en" if n in [1, 5] else "regular",
        )
    footer(d, t, lit, "演示数据")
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
    if n == 3:
        zoom = 1.23
        center = (0.60, 0.30 + 0.16 * smooth((u - 2.5) / 2.8))
    if n == 4 and name == "policy":
        center = (0.5, 0.4)
    if n == 6:
        zoom = 1.23
        center = (0.60, 0.30)
    if n == 7 and name != "night":
        center = (0.50, 0.398)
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
    text(d, (82, 468), "挑出闲置项目", 81, "#007760")
    text(d, (89, 620), "先看清单，再授权清理。", 37, ink, "regular")
    text(d, (89, 697), "MCP 默认只读。", 37, ink, "regular")
    text(d, (89, 857), "CLI   /   MCP   /   Skill", 44, "#007760", "heavy")
    x = 757 + int(1120 * (1 - ease(u / 0.5)))
    d.rounded_rectangle((x, 183, x + 1080, 919), 40, fill=ink)
    for i, col in enumerate([mint, lime, "#54988b"]):
        d.ellipse((x + 52 + i * 34, 229, x + 70 + i * 34, 247), fill=col)
    text(d, (x + 1010, 239), "RustSpace   /   MCP", 27, mint, "en", "rm")
    d.line((x + 46, 284, x + 1030, 284), fill="#397260", width=2)
    text(d, (x + 57, 357), "“ 明天要用 atlas-studio，哪些项目能清？ ”", 40, "white")
    for i, (key, desc) in enumerate(
        [
            ("rustspace_scan", "8 个项目，2 个受保护"),
            ("rustspace_plan", "3 个候选，预计回收 5.30 GiB"),
            ("rustspace_clean", "需要写入权限和确认，尚未执行"),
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
        [("macOS   arm64", 6.20), ("Windows   x64", 6.47), ("Linux   x64", 9.88)]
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
    text(d, (x + 53, 508), "4,000 个模拟项目", 43, "white")
    text(d, (x + 49, 653), "53.27", 147, mint, "heavy")
    text(d, (x + 554, 676), "MiB", 72, mint, "en")
    text(d, (x + 55, 773), "物理内存占用中位数", 40, "white")
    text(d, (x + 55, 855), "长列表按可见范围绘制。", 32, "#c3e0d8", "regular")
    footer(
        d,
        t,
        True,
        "内存实测   /   Apple M5  ·  macOS 27.2.1  ·  1024 × 704  ·  8 页轮换 36 秒  ·  9 次采样",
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
        for t in (
            2,
            6,
            8,
            12,
            16,
            18,
            20,
            23,
            25.8,
            28,
            30,
            33,
            35,
            37,
            41,
            42.6,
            43.6,
            47,
            55,
            63,
            69,
        ):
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
        "title=RustSpace v0.3.0 · Rust 项目磁盘管理",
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

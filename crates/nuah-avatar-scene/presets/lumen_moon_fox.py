#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Writes lumen-moon-fox.json, the preset that shows what a scene pack can do (Numas ADR 0166). Run it after changing it.

A fox of the night sky sits on a cloud before the moon. Every shape, movement and state is plain pack data: gradients, glow,
paths, repeated and orbiting shapes, motion waves, pointer following, text, and layers that change or appear per state.
The canvas is 100 by 100. A path turns and scales about the canvas's middle and keeps its place when a state changes it, so
paths move by `motion` and `follow`, and a state swaps whole layers where a shape must differ.
"""
import json
import math
import pathlib
import re

FUR, MAGIC, SKY, EYE, SCARF = "$fur", "$magic", "$sky", "$eyes", "$scarf"
CREAM, INK, BLUSH = "#fff3e2", "#1b1030", "#ff7d9c"
ALL = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting", "success", "failed", "asleep"]
layers = []


def f(n):
    return round(n, 1) if n != int(n) else int(n)


def add(shape, **kw):
    layers.append({"shape": shape, **{k: v for k, v in kw.items() if v is not None}})


def circle(x, y, r, fill=None, **kw):
    add("circle", x=f(x), y=f(y), r=f(r), fill=fill, **kw)


def ellipse(x, y, rx, ry, fill=None, **kw):
    add("ellipse", x=f(x), y=f(y), rx=f(rx), ry=f(ry), fill=fill, **kw)


def path(d, fill=None, **kw):
    add("path", d=d, fill=fill, **kw)


def line(d, stroke, width, **kw):
    add("path", d=d, stroke=stroke, width=width, **kw)


def text(x, y, size, value, fill, **kw):
    add("text", x=f(x), y=f(y), size=size, text=value, fill=fill, **kw)


def move(prop, by, period, wave=None, phase=None):
    m = {"prop": prop, "by": by, "period": period}
    if wave:
        m["wave"] = wave
    if phase is not None:
        m["phase"] = phase
    return m


# the whole fox breathes together; the head floats a touch more than the body
BODY = move("y", 0.6, 3.4)
HEAD = move("y", 1.1, 3.4)
BLINK = move("scaleY", -0.9, 4.3, "blink")
OPEN_EYES = ["idle", "listening", "thinking", "working", "writing", "speaking", "waiting"]


def head(shape, *args, follow=1.6, motion=None, **kw):
    """A layer of the head: it follows the pointer and breathes with the rest of the head."""
    shape(*args, follow=follow, motion=[HEAD, *(motion or [])], **kw)


# ---- the sky -----------------------------------------------------------------------------------------------------------
ellipse(22, 26, 30, 16, {"radial": [MAGIC, "#00000000"]}, opacity=0.2, rotate=-24, motion=[move("opacity", 0.12, 7), move("x", 4, 13)])
ellipse(84, 62, 28, 18, {"radial": [SCARF, "#00000000"]}, opacity=0.16, rotate=20, motion=[move("opacity", 0.1, 9), move("y", 3, 11)])
for n, (cx, cy, rx, ry, count, size, speed) in enumerate([(50, 46, 47, 43, 13, 0.55, 160), (46, 40, 36, 30, 9, 0.4, -220), (58, 38, 55, 34, 11, 0.3, 300)]):
    circle(cx, cy, size, "#ffffff", glow=3 if n == 0 else None, opacity=0.65, repeat={"count": count, "orbit": {"x": cx, "y": cy, "r": rx, "ry": ry}},
           motion=[move("orbit", 360, abs(speed), "loop"), move("opacity", 0.35, 1.9 + n * 0.7, phase=0.37)])
path(" ".join(f"M{x} {y - 3} Q{x} {y} {x + 3} {y} Q{x} {y} {x} {y + 3} Q{x} {y} {x - 3} {y} Q{x} {y} {x} {y - 3} Z" for x, y in [(13, 16), (89, 33)]), "#fff6c9", glow=6,
     motion=[move("opacity", -0.8, 2.6)])
line("M2 6 L15 11", "#ffffff", 0.6, glow=6, only=["idle", "success", "asleep"], opacity=0, motion=[move("opacity", 1, 6.5, "blink"), move("x", 26, 6.5, "loop"), move("y", 10, 6.5, "loop")])

# the moon, with its seas, behind the fox's head
circle(66, 27, 17, MAGIC, opacity=0.2, glow=40, motion=[move("scale", 0.08, 5)], when={"asleep": {"opacity": 0.4}, "success": {"opacity": 0.5}, "failed": {"opacity": 0.05}})
circle(66, 27, 15, {"radial": ["#ffffff", "#fff4cf", "#e6d9a8"]}, glow=14, when={"failed": {"opacity": 0.55}})
path("M68.4 21 a2.6 2.6 0 1 0 5.2 0 a2.6 2.6 0 1 0 -5.2 0 Z M72.3 31 a1.7 1.7 0 1 0 3.4 0 a1.7 1.7 0 1 0 -3.4 0 Z M58.7 19 a1.3 1.3 0 1 0 2.6 0 a1.3 1.3 0 1 0 -2.6 0 Z", "#d8c993", opacity=0.55)

# far hills
path("M0 76 C10 66 18 70 27 73 C36 62 48 66 57 72 C68 63 80 64 100 74 L100 100 L0 100 Z", "#00000038")
path("M0 84 C14 76 24 82 36 81 C50 74 64 83 76 79 C86 74 94 80 100 79 L100 100 L0 100 Z", "#00000055")

# paper lanterns drifting up
for x, y, p in [(10, 55, 0.0), (91, 52, 0.45)]:
    ellipse(x, y, 3.2, 4, {"radial": ["#fff1b8", "#ff9f45", "#c2410c"]}, glow=12, motion=[move("y", 4, 5 + p * 3), move("x", 1.5, 7 + p * 2)], when={"failed": {"opacity": 0.35}, "asleep": {"opacity": 0.5}})
    add("rect", x=x, y=f(y + 4.6), w=2.4, h=1, radius=0.4, fill="#7c2d12", motion=[move("y", 4, 5 + p * 3), move("x", 1.5, 7 + p * 2)])

# the ring of magic the fox sits in: it turns faster with work
ellipse(50, 88, 36, 7.5, stroke=MAGIC, width=0.5, opacity=0.45, glow=6, motion=[move("scale", 0.04, 4)], when={"working": {"opacity": 0.95}, "success": {"opacity": 0.9}, "failed": {"opacity": 0.12}})
circle(50, 88, 0.9, MAGIC, glow=8, opacity=0.9, repeat={"count": 10, "orbit": {"x": 50, "y": 88, "r": 36, "ry": 7.5}}, motion=[move("orbit", 360, 22, "loop"), move("opacity", -0.5, 1.6, phase=0.2)],
       when={"working": {"motion": [move("orbit", 360, 2.6, "loop")]}, "writing": {"motion": [move("orbit", 360, 6, "loop")]}, "success": {"motion": [move("orbit", 360, 3.5, "loop")]}, "failed": {"opacity": 0.15}, "asleep": {"opacity": 0.3}})

# the cloud
for x, y, rx, ry in [(31, 87, 14, 6.5), (69, 87, 14, 6.5), (50, 89.5, 22, 8)]:
    ellipse(x, y, rx, ry, {"linear": ["#ffffff", "#c9d4ff", "#8f9be0"]}, motion=[move("y", 0.7, 4.4)])

# ---- three tails, swaying behind ---------------------------------------------------------------------------------------
TAILS = [
    # right and high
    ("M55 84 C74 94 99 84 97 62 C96 50 90 43 83 37 C85 47 82 53 76 58 C69 64 62 66 55 70 Z", "M83 37 C90 43 96 50 97 62 C93 60 91 62 90 66 C87 60 84 62 81 59 C84 53 85.5 46 83 37 Z", 2.6, 3.9),
    # left, lower
    ("M45 84 C26 93 2 86 3 68 C3.5 59 8 53 15 49 C14 57 17 62 23 66 C30 70 38 71 45 73 Z", "M15 49 C8 53 3.5 59 3 68 C7 66 9 68 10 72 C13 66 16 69 19 65 C15.5 60 14 55 15 49 Z", -2.8, 4.4),
    # left, tall, behind
    ("M44 74 C26 74 9 60 10 42 C10.5 34 15 28 22 24 C21 33 24 38 29 43 C36 50 44 56 49 66 Z", "M22 24 C15 28 10.5 34 10 42 C13.5 40 15.5 42 16.5 46 C19 40 22 43 25 39 C22 34 21 30 22 24 Z", -2.0, 5.1),
]
def shrink(d, by=0.84, at=(50, 76)):
    """A path's points drawn towards one of them; the paths here use only absolute pairs."""
    n = [-1]

    def one(m):
        n[0] += 1
        axis = n[0] % 2
        return f"{round(at[axis] + (float(m.group()) - at[axis]) * by, 1):g}"

    return re.sub(r"-?\d+(?:\.\d+)?", one, d)


for d, tip, by, period in [TAILS[2], TAILS[0], TAILS[1]]:
    happy = {"success": {"motion": [BODY, move("rotate", by * 2.6, 0.7)]}, "thinking": {"motion": [BODY, move("rotate", by * 1.4, 1.8)]},
             "failed": {"motion": [move("y", 0.3, 6)]}, "asleep": {"motion": [move("y", 0.9, 5.5)]}}
    path(shrink(d), FUR, stroke="#00000066", width=1.1, motion=[BODY, move("rotate", by, period)], when=happy)
    path(shrink(tip), CREAM, motion=[BODY, move("rotate", by, period)], when=happy)

# ---- the body ----------------------------------------------------------------------------------------------------------
path("M35 86 C30 72 36 60 50 60 C64 60 70 72 65 86 C60 90 40 90 35 86 Z", FUR, stroke="#00000030", width=0.6, motion=[BODY])
path("M43 63 C40 72 43 82 50 85 C57 82 60 72 57 63 L54 67 L52 64 L50 69 L48 64 L46 67 Z", CREAM, motion=[BODY])
ellipse(41.5, 86, 5.2, 3.4, {"radial": ["#ffffff", CREAM, "#e7cfb4"]}, motion=[BODY], when={"working": {"motion": [BODY, move("y", -2, 0.45)]}, "success": {"motion": [BODY, move("y", -4, 0.6)]}})
ellipse(58.5, 86, 5.2, 3.4, {"radial": ["#ffffff", CREAM, "#e7cfb4"]}, motion=[BODY], when={"working": {"motion": [BODY, move("y", -2, 0.45, phase=0)]}, "writing": {"motion": [BODY, move("x", 3, 0.5)]}, "success": {"motion": [BODY, move("y", -4, 0.6)]}})
# the scarf and its loose end
path("M37 62 C44 68 56 68 63 62 L64 66.5 C56 73.5 44 73.5 36 66.5 Z", SCARF, stroke="#00000040", width=0.5, motion=[BODY])
path("M57 68 C64 71 66 77 71 78 L67 82 C61 80 60 75 55 71 Z", SCARF, stroke="#00000040", width=0.5, motion=[BODY, move("rotate", 2.2, 2.1)], when={"success": {"motion": [BODY, move("rotate", 5, 0.6)]}, "asleep": {"motion": [BODY]}})
circle(50, 69.5, 2.1, {"radial": ["#fffbe6", "#ffd45c", "#b7791f"]}, glow=7, motion=[BODY, move("scale", 0.12, 2.3)])

# ---- ears: alert, at ease, or drooping --------------------------------------------------------------------------------
UP = ["listening", "waiting", "success"]
DOWN = ["failed", "asleep"]
for outer, inner, side in [
    ("M32 33 C28 20 28 12 30 8 C37 12 43 19 45 27 Z", "M33 29 C31 21 31 16 32 14 C36 17 40 22 41 26 Z", 1),
    ("M68 33 C72 20 72 12 70 8 C63 12 57 19 55 27 Z", "M67 29 C69 21 69 16 68 14 C64 17 60 22 59 26 Z", -1),
]:
    head(path, outer, FUR, follow=1.1, stroke="#00000030", width=0.6, **{"except": UP + DOWN}, motion=[move("rotate", side * 1.1, 5.2, "blink")])
    head(path, inner, {"linear": [BLUSH, "#ffc2d1"]}, follow=1.1, **{"except": UP + DOWN}, motion=[move("rotate", side * 1.1, 5.2, "blink")])
head(path, "M31 33 C25 18 25 8 28 3 C37 8 44 17 46 27 Z M69 33 C75 18 75 8 72 3 C63 8 56 17 54 27 Z", FUR, follow=1.1, stroke="#00000030", width=0.6, only=UP)
head(path, "M32 29 C29 19 28 13 29.5 9 C35 13 40 19 42 25 Z M68 29 C71 19 72 13 70.5 9 C65 13 60 19 58 25 Z", "#ffb3c6", follow=1.1, only=UP)
head(path, "M33 36 C22 30 15 31 11 35 C17 42 25 45 33 44 Z M67 36 C78 30 85 31 89 35 C83 42 75 45 67 44 Z", FUR, follow=1.1, stroke="#00000030", width=0.6, only=DOWN)

# ---- the head ----------------------------------------------------------------------------------------------------------
# its shadow on the body
ellipse(50, 63.5, 17, 4.5, "#00000030", follow=1, motion=[BODY])
head(path, "M50 22 C65 22 74 33 74 45 L80 51 L73 52 L76 57 L68 57 C63 63 56 65 50 65 C44 65 37 63 32 57 L24 57 L27 52 L20 51 L26 45 C26 33 35 22 50 22 Z", FUR, stroke="#00000030", width=0.6)
head(ellipse, 41, 31, 11, 6.5, {"radial": ["#ffffff", "#ffffff00"]}, opacity=0.35, rotate=-24)
head(path, "M50 46 C54 40 66 40 70 48 L74 54 L68 55 C64 61 57 64 50 64 C43 64 36 61 32 55 L26 54 L30 48 C34 40 46 40 50 46 Z", CREAM, follow=2)
# the star on its brow
head(circle, 50, 31, 3.2, MAGIC, follow=2.2, opacity=0.3, glow=28, motion=[move("scale", 0.25, 2.2)], when={"thinking": {"opacity": 1, "motion": [HEAD, move("scale", 0.6, 0.9)]}, "working": {"opacity": 1}, "success": {"opacity": 1}, "failed": {"opacity": 0.1}, "asleep": {"opacity": 0.3}})
head(path, "M50 25.5 L51.6 29.4 L55.5 31 L51.6 32.6 L50 36.5 L48.4 32.6 L44.5 31 L48.4 29.4 Z", MAGIC, follow=2.2, glow=10, stroke="#ffffff", width=0.35)

# ---- eyes --------------------------------------------------------------------------------------------------------------
WIDE = {"listening": {"ry": 7.6, "rx": 6.1}, "waiting": {"ry": 7.8, "rx": 6.3}, "working": {"ry": 4}}
PAIR = {"count": 2, "step": {"x": 23}}
head(ellipse, 38.5, 45, 5.6, 6.8, "#ffffff", follow=2.4, only=OPEN_EYES, repeat=PAIR, motion=[BLINK], when=WIDE)
look = {"thinking": {"x": 39.9, "y": 42.8}, "writing": {"y": 47, "motion": [HEAD, BLINK, move("x", 1.6, 1.1)]}}
head(ellipse, 38.5, 45.6, 4.3, 5.4, {"radial": ["#ffffff", EYE, EYE, INK]}, follow=3.4, only=OPEN_EYES, repeat=PAIR, motion=[BLINK], when={**look, "listening": {"rx": 4.8, "ry": 6.1}, "waiting": {"rx": 5, "ry": 6.4}, "working": {"ry": 3.2}})
head(ellipse, 38.5, 45.9, 2.2, 3.1, INK, follow=3.8, only=OPEN_EYES, repeat=PAIR, motion=[BLINK], when={**look, "working": {"ry": 2}})
head(circle, 36.8, 43, 1.5, "#ffffff", follow=3.2, only=OPEN_EYES, repeat=PAIR, motion=[BLINK], glow=2)
head(circle, 40.3, 48, 0.7, "#ffffff", follow=3.6, only=OPEN_EYES, repeat=PAIR, motion=[BLINK, move("opacity", -0.6, 1.7)])
head(line, "M33.5 46.5 Q38.5 40 43.5 46.5 M56.5 46.5 Q61.5 40 66.5 46.5", INK, 1.7, follow=2.4, only=["success"])
head(line, "M33.5 45 Q38.5 50 43.5 45 M56.5 45 Q61.5 50 66.5 45", INK, 1.4, follow=2.4, only=["asleep"])
head(ellipse, 38.5, 46.5, 3.9, 4.4, {"radial": ["#ffffff", EYE, INK]}, follow=2.8, only=["failed"], repeat=PAIR)
head(circle, 37.2, 45, 1.2, "#ffffff", follow=2.8, only=["failed"], repeat=PAIR)
# worried brows, and a tear
head(line, "M32 39 L43.5 36 M68 39 L56.5 36", INK, 1.3, follow=2, only=["failed"])
head(line, "M33 36.5 L43 37.5 M67 36.5 L57 37.5", INK, 1.2, follow=2, only=["working"])
head(ellipse, 33.5, 51, 1.5, 2.3, {"radial": ["#ffffff", "#7dd3fc", "#0ea5e9"]}, follow=2.4, only=["failed"], glow=5, motion=[move("y", 9, 1.6, "loop"), move("opacity", -1, 1.6, "loop")])
# blush, nose, whiskers
head(ellipse, 31.5, 52.5, 3.6, 2, BLUSH, follow=2.2, repeat={"count": 2, "step": {"x": 37}}, opacity=0.4, when={"success": {"opacity": 0.85}, "speaking": {"opacity": 0.55}, "failed": {"opacity": 0.15}})
head(path, "M46.8 51.4 C47.5 49.8 52.5 49.8 53.2 51.4 C52.6 53.2 51 54.4 50 54.6 C49 54.4 47.4 53.2 46.8 51.4 Z", INK, follow=3)
head(circle, 48.8, 51.3, 0.65, "#ffffff", follow=3, opacity=0.8)
head(line, "M29 51 L19 49 M29 54 L19 55 M71 51 L81 49 M71 54 L81 55", "#ffffffaa", 0.45, follow=2.6, motion=[move("rotate", 0.6, 3.1)])
# mouths
head(line, "M45 56.5 Q47.5 59.5 50 56.8 Q52.5 59.5 55 56.5", INK, 0.95, follow=2.8, only=["idle", "listening", "writing"])
head(line, "M47 58 L53 57.4", INK, 0.95, follow=2.8, only=["thinking", "working"])
head(ellipse, 50, 59.2, 2.9, 2.9, {"radial": ["#ff9db3", "#7a1f45"]}, follow=2.8, only=["speaking"], motion=[move("scaleY", -0.75, 0.34)], stroke=INK, width=0.6)
head(ellipse, 50, 59, 1.7, 2.1, INK, follow=2.8, only=["waiting", "asleep"], motion=[move("scale", 0.14, 3.4)])
head(path, "M44 56 Q50 54.5 56 56 Q55 63.5 50 63.5 Q45 63.5 44 56 Z", "#7a1f45", follow=2.8, only=["success"], stroke=INK, width=0.7)
head(ellipse, 50, 61.4, 2.8, 1.5, "#ff9db3", follow=2.8, only=["success"])
head(line, "M45.5 60 Q50 55.8 54.5 60", INK, 1, follow=2.8, only=["failed"])

# ---- what each state brings with it ------------------------------------------------------------------------------------
# listening: sound coming in from both sides
for n, r in enumerate([5, 9, 13]):
    for sx, d in [(1, f"M{14 - n * 3.4} {45 - r} Q{9 - n * 4.4} 45 {14 - n * 3.4} {45 + r}"), (-1, f"M{86 + n * 3.4} {45 - r} Q{91 + n * 4.4} 45 {86 + n * 3.4} {45 + r}")]:
        line(d, "#ffffff", 1.7 - n * 0.3, glow=9, only=["listening"], motion=[move("opacity", -0.7, 1.2), move("x", sx * (1.5 + n * 0.5), 1.2 + n * 0.15)])
# thinking: runes circling and a rising thought
circle(50, 38, 1.5, MAGIC, glow=10, only=["thinking"], repeat={"count": 7, "orbit": {"x": 50, "y": 34, "r": 37, "ry": 11}}, motion=[move("orbit", 360, 3.6, "loop"), move("scale", 0.5, 1.3, phase=0.14)])
for n, (x, y, r) in enumerate([(76, 22, 1.6), (82, 16, 2.6), (89, 9, 3.8)]):
    circle(x, y, r, "#ffffff", glow=5, only=["thinking"], motion=[move("y", -1.6, 1.8 + n * 0.2), move("opacity", -0.5, 1.8, phase=0)])
# working: two gears of light, turning
for gx, gy, r, teeth, turn in [(85, 66, 6.5, 8, 3.2), (93, 77, 4.2, 6, -2.2)]:
    circle(gx, gy, r - 1.4, stroke=MAGIC, width=2.1, glow=6, only=["working"])
    circle(gx, gy, 1.35, MAGIC, glow=6, only=["working"], repeat={"count": teeth, "orbit": {"x": gx, "y": gy, "r": r}}, motion=[move("orbit", 360 if turn > 0 else -360, abs(turn), "loop")])
circle(16, 70, 0.8, "#fff6c9", glow=8, only=["working"], repeat={"count": 6, "step": {"x": 2.4, "y": -4}}, motion=[move("opacity", -1, 0.9, phase=0.17), move("x", 3, 0.9, phase=0.2)])
# writing: a scroll, its lines appearing, and a quill
add("rect", x=18, y=77, w=22, h=17, radius=2, fill={"linear": ["#fffaf0", "#f2deb0"]}, stroke="#a16207", width=0.6, rotate=-8, only=["writing"], glow=4)
for n, w in enumerate([15, 13, 16, 9]):
    add("rect", x=f(17.2 + (n * 0.45) - (16 - w) / 2), y=f(72.3 + n * 3.2), w=w, h=1, radius=0.5, fill="#4c1d95", rotate=-8, only=["writing"], motion=[move("opacity", -1, 3.2, "step", None), move("scale", -0.06 * (n + 1), 3.2)] if n % 2 else [move("opacity", -0.35, 1.1 + n * 0.3)])
line("M24 79 C27 71 34 65 39 62 C38 69 33 74 27 77 Z", "#ffffff", 0.8, fill=MAGIC, only=["writing"], motion=[move("x", -7, 0.8), move("y", 2.5, 0.4)])
# speaking: notes drifting out
for n, (x, y, v) in enumerate([(78, 52, "♪"), (84, 42, "♫"), (17, 46, "♪")]):
    text(x, y, 9 - n, v, MAGIC, glow=7, only=["speaking"], motion=[move("y", -12, 1.9 + n * 0.3, "loop"), move("x", 2.5, 0.9 + n * 0.2), move("opacity", -1, 1.9 + n * 0.3, "loop")])
# waiting: a golden question, asking for you
circle(84, 20, 10, {"radial": ["#fde68a", "#00000000"]}, only=["waiting"], motion=[move("scale", 0.3, 1.1)])
text(84, 21, 17, "?", "#ffd45c", glow=12, only=["waiting"], motion=[move("rotate", 11, 1.3), move("scale", 0.12, 0.65)])
circle(84, 20, 0.8, "#fde68a", glow=6, only=["waiting"], repeat={"count": 8, "orbit": {"x": 84, "y": 20, "r": 11}}, motion=[move("orbit", 360, 5, "loop"), move("opacity", -0.7, 0.8, phase=0.25)])
# success: fireworks and falling petals
for n, (x, y, colour, period) in enumerate([(19, 22, MAGIC, 1.5), (83, 16, "#ffd45c", 1.9), (14, 62, SCARF, 1.7), (88, 58, "#ffffff", 2.2)]):
    circle(x, y, 1.1, colour, glow=9, only=["success"], repeat={"count": 12, "orbit": {"x": x, "y": y, "r": 10, "ry": 10}}, motion=[move("opacity", -1, period, "loop"), move("scale", 1.1, period, "loop"), move("orbit", 40, period, "loop")])
    circle(x, y, 2.2, "#ffffff", glow=14, only=["success"], motion=[move("opacity", -1, period, "loop")])
for x, p in [(6, 0.0), (31, 0.3), (72, 0.6)]:
    ellipse(x, 2, 1.6, 0.9, SCARF, only=["success"], repeat={"count": 3, "step": {"x": 9, "y": 6}}, motion=[move("y", 80, 3.2 + p, "loop"), move("x", 5, 1.1 + p, phase=0.3), move("rotate", 180, 1.4, phase=0.2)])
# failed: a small rain cloud of its own
path("M35.5 9 a5.5 5.5 0 1 0 11 0 a5.5 5.5 0 1 0 -11 0 Z M43 6.5 a7 7 0 1 0 14 0 a7 7 0 1 0 -14 0 Z M54 9.5 a5 5 0 1 0 10 0 a5 5 0 1 0 -10 0 Z", "#8494ad", glow=4, only=["failed"], motion=[move("x", 2.5, 3.5)])
add("rect", x=33, y=15, w=0.7, h=3.2, radius=0.35, fill="#7dd3fc", only=["failed"], repeat={"count": 8, "step": {"x": 4.8, "y": 0}}, motion=[move("y", 15, 0.9, "loop", 0.37), move("opacity", -1, 0.9, "loop", 0.37)])
# asleep: the night grows deeper, and Zs rise
add("rect", x=50, y=50, w=100, h=100, fill="#05031a", opacity=0.34, only=["asleep"])
for n in range(3):
    text(72 + n * 6, 30 - n * 8, 6 + n * 2, "Z", "#dbe4ff", glow=6, only=["asleep"], motion=[move("y", -7, 3, "loop"), move("x", 2, 1.5 + n * 0.3), move("opacity", -1, 3, "loop")])
circle(30, 60, 2.6, {"radial": ["#ffffff", "#bae6fd55"]}, only=["asleep"], motion=[move("scale", 0.7, 3.4), move("opacity", -0.3, 3.4)])
# a firefly or two, always about
circle(22, 40, 0.9, "#f7ff9e", glow=10, follow=-3, motion=[move("x", 7, 6.3), move("y", 5, 4.1), move("opacity", -0.7, 1.4)])
circle(80, 70, 0.7, "#f7ff9e", glow=9, follow=-2, motion=[move("x", -6, 5.2), move("y", 7, 7.3), move("opacity", -0.7, 1.9)])

pack = {
    "format": 1,
    "id": "lumen-moon-fox",
    "name": "Lumen the Moon Fox",
    "options": [
        {"key": "fur", "label": "Fur", "choices": ["#ff8a4c", "#eef1ff", "#9b7bf5", "#f58fbd", "#3ecfbc", "#52607e"]},
        {"key": "magic", "label": "Magic", "choices": ["#7dd3fc", "#fde68a", "#f0abfc", "#86efac", "#fda4af"]},
        {"key": "sky", "label": "Night sky", "choices": ["#33298a", "#0d4b6e", "#5b2160", "#14503a", "#232a3d"]},
        {"key": "eyes", "label": "Eyes", "choices": ["#7c3aed", "#0891b2", "#d97706", "#059669", "#db2777"]},
        {"key": "scarf", "label": "Scarf", "choices": ["#e11d48", "#2563eb", "#f59e0b", "#7c3aed", "#0f9d76"]},
    ],
    "background": {"radial": [SKY, SKY, "#070619"]},
    "layers": layers,
}

# --- the limits a pack is held to
drawn = sum(max([l.get("repeat", {}).get("count", 1)] + [w.get("repeat", {}).get("count", 1) for w in l.get("when", {}).values()]) for l in layers)
body = json.dumps(pack, ensure_ascii=False, separators=(",", ":"))
print(f"{len(layers)} of 120 layers, {drawn} of 400 shapes, {len(body.encode())} of 48000 bytes")
assert len(layers) <= 120 and drawn <= 400 and len(body.encode()) <= 48000
pathlib.Path(__file__).with_name("lumen-moon-fox.json").write_text(body + "\n")

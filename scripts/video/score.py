"""Original 80 BPM electric piano and sustained strings. No transition cues."""

import wave
from pathlib import Path

import numpy as np

rate = 48000
duration = 72
audio = np.zeros((rate * duration, 2))


def note(start, key, level, pan, sustain=False):
    size = min(int(rate * (5 if sustain else 3.5)), len(audio) - round(start * rate))
    if size <= 0:
        return
    time = np.arange(size) / rate
    phase = 2 * np.pi * 440 * 2 ** ((key - 69) / 12) * time
    if sustain:
        source = (np.sin(phase * 1.0015) + np.sin(phase * 0.9985)) / 2
        env = np.sin(np.pi * time / 5) ** 2
    else:
        source = np.sin(phase) + 0.19 * np.sin(phase * 2.001) * np.exp(-2 * time)
        source += 0.05 * np.sin(phase * 3.002) * np.exp(-3 * time)
        env = (1 - np.exp(-65 * time)) * np.exp(-1.65 * time)
    env *= np.clip((size / rate - time) / 0.16, 0, 1)
    i = round(start * rate)
    audio[i : i + size] += (source * env * level)[:, None] * [1 - pan, 1 + pan]


# One phrase spans eight bars. Vary the voicing and leave space between phrases.
harmony = [
    (48, 55, 59, 64),
    (47, 55, 62, 67),
    (45, 52, 60, 64),
    (43, 52, 59, 62),
    (41, 48, 57, 60),
    (40, 48, 55, 60),
    (38, 45, 53, 60),
    (43, 50, 57, 59),
]
melody = [
    (67, 71, 72),
    (71, 67),
    (64, 67, 69),
    (67,),
    (65, 69, 72),
    (71, 67),
    (65, 64, 62),
    (62, 67),
    (64, 67),
    (62, 59, 62),
    (60, 64, 67),
    (64,),
    (69, 67, 65),
    (64, 60),
    (62, 65, 69),
    (67,),
    (72, 71, 67),
    (71, 74),
    (72, 69, 67),
    (64, 67),
    (65, 69),
    (67, 62, 59),
    (60, 64, 67),
    (72,),
]
for bar, phrase in enumerate(melody):
    start = bar * 3
    chord = harmony[bar % 8 if bar < 21 else (7 if bar == 21 else 0)]
    for j, key in enumerate(chord):
        note(start + j * 0.024, key, 0.028, (j - 1.5) * 0.25, True)
    note(start, chord[0], 0.080, -0.1)
    if bar < 23:
        note(start + 0.75, chord[1], 0.040, -0.24)
        note(start + 1.50, chord[2], 0.038, 0.24)
    for k, key in enumerate(phrase):
        note(start + (0.08, 1.15, 2.27)[k], key, 0.078 - k * 0.009, 0.1)

for delay, gain in [(0.087, 0.08), (0.151, 0.06), (0.286, 0.04)]:
    shift = round(rate * delay)
    audio[shift:] += audio[:-shift, ::-1] * gain
fade = np.arange(len(audio)) / rate
audio *= (np.minimum(fade / 1.3, 1) * np.minimum(fade[::-1] / 3.2, 1))[:, None]
audio *= 0.032 / np.sqrt(np.mean(audio**2))
assert np.max(np.abs(audio)) < 0.65
Path(".work").mkdir(exist_ok=True)
with wave.open(".work/score.wav", "wb") as f:
    f.setparams((2, 2, rate, 0, "NONE", "NONE"))
    f.writeframes((audio * 32767).astype("<i2").tobytes())

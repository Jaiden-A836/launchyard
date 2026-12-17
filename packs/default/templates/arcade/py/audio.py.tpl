"""Sound of @@title@@, synthesized from code. No audio files are shipped.

The "@@slot.theme.name@@" sound set starts from a @@slot.theme.wave@@ voice around
@@slot.theme.root@@ Hz at @@slot.theme.tempo@@ beats per minute. The seed then changes
the key, the lead voice, how every effect is built and how the music is composed
(bass line, drums, melody), so two games rarely sound alike. Playback uses the
player that comes with the system (afplay, paplay or aplay, winsound), so there
is nothing to install.
"""

import io
import math
import os
import random
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import wave

SAMPLE_RATE = 22050
ROOT_HZ = @@slot.theme.root@@
TEMPO = @@slot.theme.tempo@@
SCALE = (@@slot.theme.scale@@)
LOOP_BEATS = 32
THEME_LEAD = "@@slot.theme.wave@@".lower()
EFFECTS = ("move", "collect", "hit", "win", "lose", "jump", "level")


class Voice:
    """The choices a seed makes for the sound of one game."""

    def __init__(self, seed):
        rng = random.Random(seed * 1000003 + 5150)
        self.lead = THEME_LEAD if rng.random() < 0.55 else rng.choice(("square", "triangle", "saw", "sine"))
        self.design = {name: rng.randrange(3) for name in EFFECTS}
        self.shift = rng.randint(-3, 4)
        self.tempo = TEMPO * (0.88 + rng.randrange(25) / 100)
        self.bass = rng.randrange(4)
        self.drums = rng.randrange(3)
        self.density = 0.5 + rng.randrange(36) / 100
        self.phrase = rng.choice((4, 6, 8))
        self.high = rng.random() < 0.4


def tempo(seed):
    """Beats per minute of the music for a seed."""
    return Voice(seed).tempo


def pitch(degree, shift=0):
    """Frequency of a scale degree. Degrees above the scale continue in the next octave."""
    octave, index = divmod(degree, len(SCALE))
    return ROOT_HZ * 2 ** ((SCALE[index] + shift + 12 * octave) / 12)


def _oscillate(kind, phase, noise):
    if kind == "sine":
        return math.sin(phase * math.tau)
    if kind == "square":
        return 1.0 if phase < 0.5 else -1.0
    if kind == "triangle":
        return 4.0 * abs(phase - 0.5) - 1.0
    if kind == "saw":
        return 2.0 * phase - 1.0
    return noise.random() * 2.0 - 1.0


def _render(notes, seconds, seed):
    """Mix `(start, seconds, hz, slide, kind, volume)` notes into samples."""
    samples = [0.0] * int(seconds * SAMPLE_RATE)
    noise = random.Random(seed)
    for start, length, hz, slide, kind, volume in notes:
        first, count = int(start * SAMPLE_RATE), int(length * SAMPLE_RATE)
        phase = 0.0
        for index in range(count):
            if first + index >= len(samples):
                break
            progress = index / count
            attack = min(index / (0.004 * SAMPLE_RATE), 1.0)
            envelope = attack * (1.0 - progress) ** 1.4
            phase = (phase + hz * (1.0 + slide * progress) / SAMPLE_RATE) % 1.0
            samples[first + index] += _oscillate(kind, phase, noise) * envelope * volume
    return samples


def to_wav(samples):
    """Encode samples between -1 and 1 as a 16 bit mono WAV file."""
    frames = b"".join(struct.pack("<h", int(max(-1.0, min(1.0, s)) * 0.8 * 32767)) for s in samples)
    buffer = io.BytesIO()
    with wave.open(buffer, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(SAMPLE_RATE)
        out.writeframes(frames)
    return buffer.getvalue()


def effect_samples(name):
    """Samples of one effect."""
    if name == "move":
        return _render([(0.0, 0.06, pitch(2), 0.15, LEAD, 0.35)], 0.06, 1)
    if name == "collect":
        return _render([(0.0, 0.08, pitch(4), 0.0, LEAD, 0.5), (0.07, 0.16, pitch(7), 0.0, LEAD, 0.5)], 0.24, 2)
    if name == "hit":
        return _render([(0.0, 0.28, pitch(0), -0.7, "noise", 0.7), (0.0, 0.2, pitch(-3), -0.5, "square", 0.35)], 0.3, 3)
    if name == "win":
        return _render([(i * 0.1, 0.22, pitch(i * 2), 0.0, LEAD, 0.45) for i in range(5)], 0.75, 4)
    if name == "lose":
        return _render([(i * 0.16, 0.3, pitch(4 - i * 2), -0.08, "saw", 0.4) for i in range(4)], 0.95, 5)
    raise KeyError(name)


def music_samples(seed):
    """A looping tune composed from `seed`: a walking bass and a lead melody."""
    beat = 60.0 / TEMPO
    rng = random.Random(seed * 7919 + 77)
    notes = []
    degree = rng.randrange(len(SCALE))
    for step in range(LOOP_BEATS * 2):
        start = step * beat / 2.0
        if step % 4 == 0:
            bass = 0 if step % 8 == 0 else 2
            notes.append((start, beat * 1.6, pitch(bass - len(SCALE)), 0.0, "triangle", 0.5))
        if rng.random() < 0.7:
            degree = max(0, min(len(SCALE) + 2, degree + rng.randint(-2, 2)))
            notes.append((start, beat * 0.45, pitch(degree), 0.0, LEAD, 0.22))
    return _render(notes, LOOP_BEATS * beat, seed)


def effect_samples(name, seed):
    """Samples of one effect. The seed decides which of three designs the effect uses."""
    v = Voice(seed)
    lead = v.lead

    def b(start, length, degree, slide, kind, volume):
        return (start, length, pitch(degree, v.shift), slide, kind, volume)

    design = v.design[name]
    table = {
        "move": [
            ([b(0.0, 0.06, 2, 0.15, lead, 0.35)], 0.06),
            ([b(0.0, 0.04, 0, 0.0, "noise", 0.12), b(0.0, 0.05, -4, -0.1, "sine", 0.4)], 0.05),
            ([b(0.0, 0.03, 3, 0.0, lead, 0.3), b(0.03, 0.04, 5, 0.0, lead, 0.3)], 0.07),
        ],
        "collect": [
            ([b(0.0, 0.08, 4, 0.0, lead, 0.5), b(0.07, 0.16, 7, 0.0, lead, 0.5)], 0.24),
            ([b(i * 0.06, 0.12, 3 + i * 2, 0.0, lead, 0.45) for i in range(3)], 0.3),
            ([b(0.0, 0.2, 3, 1.0, "square", 0.35), b(0.1, 0.12, 8, 0.0, "sine", 0.3)], 0.22),
        ],
        "hit": [
            ([b(0.0, 0.28, 0, -0.7, "noise", 0.7), b(0.0, 0.2, -3, -0.5, "square", 0.35)], 0.3),
            ([b(0.0, 0.3, 1, -0.6, "saw", 0.5), b(0.05, 0.2, 0, 0.0, "noise", 0.3)], 0.32),
            ([b(0.0, 0.35, -2, -0.8, "sine", 0.7), b(0.0, 0.12, 0, 0.0, "noise", 0.5)], 0.36),
        ],
        "win": [
            ([b(i * 0.1, 0.22, i * 2, 0.0, lead, 0.45) for i in range(5)], 0.75),
            ([b(0.0, 0.15, 0, 0.0, lead, 0.4), b(0.15, 0.15, 2, 0.0, lead, 0.4),
              b(0.3, 0.45, 4, 0.0, lead, 0.4), b(0.3, 0.45, 7, 0.0, "triangle", 0.3)], 0.8),
            ([b(0.0, 0.08, 4, 0.0, lead, 0.4), b(0.08, 0.08, 5, 0.0, lead, 0.4), b(0.16, 0.08, 4, 0.0, lead, 0.4),
              b(0.24, 0.08, 5, 0.0, lead, 0.4), b(0.32, 0.4, 9, 0.0, lead, 0.5)], 0.75),
        ],
        "lose": [
            ([b(i * 0.16, 0.3, 4 - i * 2, -0.08, "saw", 0.4) for i in range(4)], 0.95),
            ([b(0.0, 0.8, 5, -0.7, "sine", 0.6), b(0.0, 0.8, 2, -0.5, "triangle", 0.3)], 0.85),
            ([b(0.0, 0.2, 3, 0.0, "square", 0.35), b(0.25, 0.2, 1, 0.0, "square", 0.35),
              b(0.5, 0.45, -2, -0.2, "square", 0.35)], 0.95),
        ],
        "jump": [
            ([b(0.0, 0.14, 1, 1.4, "square", 0.3)], 0.14),
            ([b(0.0, 0.05, 3, 0.0, lead, 0.35), b(0.06, 0.07, 6, 0.0, lead, 0.35)], 0.14),
            ([b(0.0, 0.16, 0, 1.6, "sine", 0.5), b(0.05, 0.1, 4, 0.5, "triangle", 0.2)], 0.16),
        ],
        "level": [
            ([b(i * 0.07, 0.14, i * 2 + 2, 0.0, lead, 0.4) for i in range(4)], 0.45),
            ([b(0.0, 0.12, 2, 0.0, lead, 0.4), b(0.12, 0.12, 4, 0.0, lead, 0.4), b(0.24, 0.3, 7, 0.0, lead, 0.4)], 0.6),
            ([b(0.0, 0.14, 0, 0.0, "triangle", 0.45), b(0.14, 0.34, 5, 0.0, "triangle", 0.45)], 0.5),
        ],
    }
    notes, length = table[name][design]
    return _render(notes, length, seed + EFFECTS.index(name))


def music_samples(seed):
    """A looping tune composed from `seed`: a bass line, optional drums and a repeating melody phrase."""
    v = Voice(seed)
    beat = 60.0 / v.tempo
    total = LOOP_BEATS * beat
    size = len(SCALE)
    rng = random.Random(seed * 7919 + 77)
    notes = []

    def add(start, length, hz, slide, kind, volume):
        length = min(length, total - start - 0.03)
        if length > 0.01:
            notes.append((start, length, hz, slide, kind, volume))

    def note(start, length, degree, kind, volume):
        add(start, length, pitch(degree, v.shift), 0.0, kind, volume)

    phrase = [rng.randrange(size + 3) + (size if v.high else 0) for _ in range(v.phrase)]
    for step in range(LOOP_BEATS * 2):
        start = step * beat / 2.0
        if v.bass == 0 and step % 4 == 0:
            note(start, beat * 1.6, (0 if step % 8 == 0 else 2) - size, "triangle", 0.5)
        elif v.bass == 1 and step % 2 == 0:
            note(start, beat * 0.8, (step // 2) % 4 * 2 % size - size, "triangle", 0.45)
        elif v.bass == 2 and step % 16 == 0:
            note(start, beat * 7.5, -size, "sine", 0.5)
        elif v.bass == 3 and step % 2 == 1:
            note(start, beat * 0.4, -size if step % 8 < 4 else 2 - size, "square", 0.2)
        if v.drums >= 1 and step % 2 == 1:
            note(start, 0.04, 0, "noise", 0.12)
        if v.drums == 2 and step % 8 == 0:
            add(start, 0.12, 90.0, -0.6, "sine", 0.6)
        if rng.random() < v.density:
            degree = phrase[step % v.phrase]
            if rng.random() < 0.2:
                degree += rng.randint(-1, 1)
            note(start, beat * 0.45, max(degree, 0), v.lead, 0.22)
    return _render(notes, total, seed)


def clip(name, seed):
    """WAV data for `music` or one of the effect names; `None` for anything else."""
    if name == "music":
        return to_wav(music_samples(seed))
    if name in EFFECTS:
        return to_wav(effect_samples(name, seed))
    return None


class SoundPlayer:
    """Plays the clips through the system's own player. Silent when none is found."""

    def __init__(self, seed, enabled=True):
        self.seed = seed
        self.enabled = enabled
        self._folder = None
        self._music = None
        self._stop = threading.Event()
        self._thread = None

    def reset(self):
        """Forget the saved sound files, for example when the seed changed."""
        if self._folder:
            shutil.rmtree(self._folder, ignore_errors=True)
            self._folder = None

    def _path(self, name):
        if self._folder is None:
            self._folder = tempfile.mkdtemp(prefix="@@slug@@-sound-")
        path = os.path.join(self._folder, name + ".wav")
        if not os.path.exists(path):
            with open(path, "wb") as handle:
                handle.write(clip(name, self.seed))
        return path

    def _command(self, path):
        if sys.platform == "darwin" and shutil.which("afplay"):
            return ["afplay", path]
        for tool, args in (("paplay", []), ("aplay", ["-q"]), ("play", ["-q"])):
            if shutil.which(tool):
                return [tool, *args, path]
        return None

    def play(self, name):
        """Play an effect without waiting for it to finish."""
        if not self.enabled:
            return
        path = self._path(name)
        if sys.platform == "win32":
            import winsound

            winsound.PlaySound(path, winsound.SND_FILENAME | winsound.SND_ASYNC)
            return
        command = self._command(path)
        if command:
            subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def start_music(self):
        """Loop the music until `stop_music` is called."""
        self.stop_music()
        if not self.enabled:
            return
        path = self._path("music")
        if sys.platform == "win32":
            script = f"(New-Object Media.SoundPlayer '{path}').PlayLooping(); Start-Sleep -Seconds 86400"
            command = ["powershell", "-NoProfile", "-Command", script]
        else:
            command = self._command(path)
        if not command:
            return
        self._stop.clear()
        self._thread = threading.Thread(target=self._loop, args=(command,), daemon=True)
        self._thread.start()

    def _loop(self, command):
        while not self._stop.is_set():
            try:
                self._music = subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                self._music.wait()
            except OSError:
                return

    def stop_music(self):
        """Stop the music if it is playing."""
        self._stop.set()
        if self._music is not None and self._music.poll() is None:
            self._music.terminate()
        self._music = None

    def close(self):
        """Stop everything and remove the temporary sound files."""
        self.stop_music()
        if self._folder:
            shutil.rmtree(self._folder, ignore_errors=True)
            self._folder = None

"""Command line entry of @@title@@: opens the game window."""

import argparse
import json
import sys

from . import __version__, audio
from .game import DEFAULT_SEED, RUNNING, Game

SUPPORTED_PLATFORMS = @@platform.python_supported@@


def smoke(seed):
    """Play one automatic game and synthesize every sound; used by `--smoke`."""
    game = Game(seed)
    while game.status == RUNNING:
        game.step(game.auto_input())
    sound_bytes = sum(len(audio.clip(name, seed)) for name in (*audio.EFFECTS, "music"))
    return {"project": "@@slug@@", "status": game.status, "score": game.score, "turns": game.turn, "sound_bytes": sound_bytes}


def main(argv=None):
    """Run the program and return the exit code."""
    parser = argparse.ArgumentParser(prog="@@slug@@", description="@@title@@ - arcade game with synthesized sound")
    parser.add_argument("--seed", type=int, default=DEFAULT_SEED, help="seed for the game (default: %(default)s)")
    parser.add_argument("--no-sound", action="store_true", help="play without sound")
    parser.add_argument("--smoke", action="store_true", help="play one automatic game and print a JSON summary")
    parser.add_argument("--version", action="version", version="@@slug@@ " + __version__)
    args = parser.parse_args(argv)
    if SUPPORTED_PLATFORMS and not sys.platform.startswith(SUPPORTED_PLATFORMS):
        print("@@title@@ supports @@platform.label@@ only.", file=sys.stderr)
        return 2
    if args.smoke:
        print(json.dumps(smoke(args.seed)))
        return 0
    try:
        from . import ui

        ui.run(args.seed, sound=not args.no_sound)
    except ImportError:
        print("The window needs tkinter. On Linux install it with: sudo apt install python3-tk", file=sys.stderr)
        return 1
    except Exception as error:  # a missing display raises tkinter.TclError
        print(f"Cannot open the window: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

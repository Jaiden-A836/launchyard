"""Checks of the rules and the sound of @@title@@."""

import random
import unittest

from @@snake@@ import audio, base, game as rules
from @@snake@@.__main__ import smoke


def play(seed):
    game = rules.Game(seed)
    while game.status == base.RUNNING:
        game.step(game.auto_input())
    return game


def check_field(test, game):
    test.assertTrue(game.in_field(game.px, game.py), "the player left the field")
    test.assertNotIn((game.px, game.py), game.walls, "the player is inside a wall")
    test.assertTrue(all(game.in_field(h.x, h.y) for h in game.hazards), "a hazard left the field")
    test.assertTrue(all(game.in_field(*t) for t in game.targets), "a target left the field")
    test.assertLessEqual(game.lives, game.max_lives)


class GameTests(unittest.TestCase):
    def test_games_end_by_the_turn_limit(self):
        for seed in range(8):
            game = play(seed)
            self.assertNotEqual(game.status, base.RUNNING)
            self.assertLessEqual(game.turn, rules.TURN_LIMIT)

    def test_same_seed_plays_out_identically(self):
        self.assertEqual(play(rules.DEFAULT_SEED).summary(), play(rules.DEFAULT_SEED).summary())

    def test_everything_stays_on_the_field(self):
        for seed in (3, 11):
            game = rules.Game(seed)
            chooser = random.Random(9)
            check_field(self, game)
            while game.status == base.RUNNING:
                game.step(chooser.choice(base.COMMANDS))
                check_field(self, game)

    def test_the_game_gets_faster_but_never_stops(self):
        game = rules.Game(1)
        self.assertGreater(game.tick_ms(), 0)
        self.assertGreaterEqual(base.ramp_tick(100, 30), 50)
        self.assertLess(base.ramp_tick(100, 3), base.ramp_tick(100, 1))

    def test_finished_games_ignore_input(self):
        game = play(1)
        before = game.summary()
        game.step(base.UP)
        self.assertEqual(game.summary(), before)

    def test_a_copy_can_be_played_without_changing_the_original(self):
        game = rules.Game(2)
        before = game.summary()
        trial = game.clone()
        for _ in range(5):
            trial.step(trial.auto_input())
        self.assertEqual(game.summary(), before)


class AudioTests(unittest.TestCase):
    def test_every_effect_is_audible_for_many_seeds(self):
        for seed in range(12):
            for name in audio.EFFECTS:
                samples = audio.effect_samples(name, seed)
                self.assertGreater(len(samples), 500)
                self.assertGreater(max(abs(s) for s in samples), 0.05, name)

    def test_seeds_change_how_the_game_sounds(self):
        sets = {
            tuple((len(audio.effect_samples(n, seed)), round(sum(audio.effect_samples(n, seed)), 2)) for n in audio.EFFECTS)
            for seed in range(16)
        }
        self.assertGreaterEqual(len(sets), 14)
        tempos = {round(audio.tempo(seed), 1) for seed in range(16)}
        self.assertGreaterEqual(len(tempos), 6)

    def test_music_is_a_loop_that_depends_on_the_seed(self):
        for seed in (1, 2, 3):
            self.assertEqual(audio.music_samples(seed), audio.music_samples(seed))
            seconds = len(audio.music_samples(seed)) / audio.SAMPLE_RATE
            self.assertAlmostEqual(seconds, audio.LOOP_BEATS * 60 / audio.tempo(seed), delta=0.01)
        self.assertNotEqual(audio.music_samples(1), audio.music_samples(2))

    def test_wav_files_have_a_valid_header(self):
        data = audio.clip("collect", 1)
        self.assertEqual(data[:4], b"RIFF")
        self.assertEqual(data[8:12], b"WAVE")
        self.assertIsNotNone(audio.clip("jump", 1))
        self.assertIsNone(audio.clip("nothing", 1))

    def test_smoke_reports_sound(self):
        report = smoke(1)
        self.assertEqual(report["project"], "@@slug@@")
        self.assertGreater(report["sound_bytes"], 0)


if __name__ == "__main__":
    unittest.main()

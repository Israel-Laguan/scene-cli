"""Checks of the demo scenes that need no download, no renderer and no scene-cli. Run from the `tools` folder: python3 -m unittest verification.test_demos"""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import numpy as np

from verification import demos
from verification.demo_scenes import ARM, DEMOS, MANIFEST, SCENES, SCORES, clip_name, files, phase


class Demos(unittest.TestCase):
    def test_the_files_are_as_the_table_says(self):
        for path, text in files().items():
            self.assertEqual(path.read_text(), text, path.name)
        self.assertEqual({p.stem for p in SCENES.iterdir()}, set(DEMOS))

    def test_every_score_clip_and_time_is_that_of_the_source(self):
        about, scores = json.loads(MANIFEST.read_text()), 0
        for name, demo in DEMOS.items():
            source = json.loads((SCORES/f'{name}.json').read_text())
            scene = json.loads((SCENES/f'{name}.json').read_text())
            actors = [scene['placements'][f'Actor{i}'] for i in range(len(demo['actors']))]
            self.assertEqual([a['score']['data'] for a in actors], source['scores'], name)
            scores += len(actors)
            self.assertEqual([a['clip'] for a in demo['actors']], source['clips'])
            self.assertEqual([a['seconds'] for a in about[name]['playing'].values()], [[float(s) for s in t] for t in source['track_seconds']])
            for actor, clip in zip(actors, map(clip_name, demo['actors'])):
                self.assertIn(clip, about[name]['models'][actor['assetId']])
            used = {p['assetId'] for p in scene['placements'].values()}
            self.assertEqual(used, set(about[name]['models']))
            self.assertEqual((scene['fps'], scene['cuts'][0]['durationFrames']), (source['fps'], 121))
            self.assertLess(max(about[name]['frames']), 121)
        self.assertEqual(scores, 12)

    def test_the_source_wrote_every_checkpoint(self):
        for kind in ('stand-in', 'avatars'):
            for name, demo in DEMOS.items():
                places = json.loads((demos.PLACES/kind/f'{name}.json').read_text())
                self.assertIn('6309cab4e6bf47d47ec596f73392b9c1f7658693', places['source'])
                self.assertEqual([f['frame'] for f in places['frames']], demo['frames'])
                for frame in places['frames']:
                    self.assertEqual(len(frame['actors']), len(demo['actors']))
                    for actor, own in zip(frame['actors'], demo['actors']):
                        self.assertGreater(len(actor['joints']), 40)
                        self.assertEqual(actor['prop'] is not None, 'grip' in own['performance'])

    def test_seeds_start_a_clip_where_the_source_does(self):
        # The numbers of `seeds_give_every_actor_its_own_repeatable_phase` in the source.
        self.assertEqual([phase(s)*16777216 for s in (0, 1, 2, 50)], [0, 6850960, 13701921, 564529])

    def test_a_layer_moves_the_arm_and_nothing_else(self):
        def track(node, seconds, first):
            return node, 'rotation', np.array(seconds, '<f4'), np.array([[first+i, 0, 0, 1] for i in range(len(seconds))], '<f4')
        arm = ARM.split(',')
        under = [track(n, [0, .5, 1], 0) for n in ('spine', *arm)]
        over = [track(n, [0, 3], 10) for n in ('spine', *arm)]
        out = {t[0]: t for t in demos.layered(under, over, 2.5)}
        self.assertEqual(set(out), {'spine', *arm})
        for name, _, seconds, values in out.values():
            self.assertTrue(np.all(np.diff(seconds) > 0), name)
            self.assertEqual(values[0][0], 10 if name in arm else 0)
        # The clip below starts again at each whole second, and just before that it is at its end.
        _, _, seconds, values = out['spine']
        self.assertEqual([round(float(s), 3) for s in seconds], [0, .5, 1, 1, 1.5, 2, 2, 2.5, 3])
        self.assertEqual([int(v[0]) for v in values], [0, 1, 2]*3)
        with self.assertRaisesRegex(ValueError, 'hand.R'):
            demos.layered(under, over[:-1], 2.5)

    def test_missing_avatars_are_named(self):
        with self.assertRaisesRegex(SystemExit, r'Female_Adult_01\.mid\.glb is missing'):
            demos.build_models(Path(self.enterContext(TemporaryDirectory())), demos.ROOT/'nowhere')


if __name__ == '__main__':
    unittest.main()

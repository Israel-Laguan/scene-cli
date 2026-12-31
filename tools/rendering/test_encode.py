"""The video tool refuses what is not a whole sequence, and leaves other files alone. Needs Pillow, ffmpeg and ffprobe.

In tools: python3 -m unittest rendering.test_encode
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest
from unittest import mock

from PIL import Image

from rendering import encode


class Encode(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)
        self.folder = self.work/'shot-1'
        self.folder.mkdir()
        self.sequence = {'cutId': 'a', 'fps': 30, 'durationFrames': 5, 'width': 65, 'height': 33, 'frames': {}}
        for i in range(5):
            path = self.frame(i)
            Image.new('RGB', (65, 33), (90+i*30, 0, 0)).save(path)
            self.sequence['frames'][str(i)] = hashlib.sha256(path.read_bytes()).hexdigest()
        self.write()

    @property
    def record(self):
        return self.folder/'a-pbr.sequence.json'

    def frame(self, i, folder=None):
        return (folder or self.folder)/f'a-{i:05}-pbr.png'

    def write(self):
        self.record.write_text(json.dumps(self.sequence))

    def test_a_whole_sequence_becomes_a_video(self):
        # Another video that only looks like a temporary file.
        other = self.work/'out.part.mp4'
        other.write_text('mine')
        made = encode.encode(self.record, self.work/'out.mp4')
        self.assertEqual((made['nb_read_frames'], made['width'], made['height']), ('5', 64, 32))
        self.assertEqual(sorted(p.name for p in self.work.iterdir()), ['out.mp4', 'out.part.mp4', 'shot-1'])
        self.assertEqual(other.read_text(), 'mine')

    def test_a_video_that_comes_meanwhile_stays(self):
        out, run = self.work/'out.mp4', encode.subprocess.run

        def slow(*args, **more):
            out.write_text('mine')
            return run(*args, **more)
        with mock.patch.object(encode.subprocess, 'run', slow), self.assertRaises(FileExistsError):
            encode.encode(self.record, out)
        self.assertEqual(out.read_text(), 'mine')
        out.unlink()
        # On a drive without links, it comes in the last moment.
        def link(*_):
            out.write_text('mine')
            raise PermissionError
        with mock.patch.object(encode.os, 'link', link), self.assertRaises(FileExistsError):
            encode.encode(self.record, out)
        self.assertEqual(out.read_text(), 'mine')
        out.unlink()
        with mock.patch.object(encode.os, 'link', side_effect=PermissionError), mock.patch.object(encode.shutil, 'copyfileobj', side_effect=OSError('full')):
            with self.assertRaisesRegex(OSError, 'full'):
                encode.encode(self.record, out)
        self.assertFalse(out.exists())
        with mock.patch.object(encode.os, 'link', side_effect=PermissionError):
            encode.encode(self.record, out)
        self.assertGreater(out.stat().st_size, 500)

    def test_a_percent_sign_in_the_folder_is_only_a_name(self):
        # ffmpeg would read %% as %, and find other pictures there.
        folder, other = self.work/'shot%%', self.work/'shot%'
        self.folder = self.folder.rename(folder)
        other.mkdir()
        for i in range(5):
            Image.new('RGB', (64, 32), (0, 255, 0)).save(self.frame(i, other))
        encode.encode(self.record, self.work/'out.mp4')
        encode.subprocess.run(['ffmpeg', '-v', 'error', '-i', self.work/'out.mp4', '-frames:v', '1', self.work/'first.png'], check=True)
        with Image.open(self.work/'first.png') as first:
            red, green, _ = first.convert('RGB').getpixel((30, 15))
        self.assertGreater(red, 60)
        self.assertLess(green, 40)

    def test_a_timeline_becomes_one_film(self):
        second = self.work/'my shot#2'
        shutil.copytree(self.folder, second)
        for path in second.glob('*.png'):
            Image.new('RGB', (65, 33), (0, 200, 0)).save(path)
        frames = {str(i): hashlib.sha256(self.frame(i, second).read_bytes()).hexdigest() for i in range(5)}
        (second/self.record.name).write_text(json.dumps({**self.sequence, 'frames': frames}))

        def clip(url, start=0, count=5, schema='ImageSequenceReference.1'):
            time = lambda v: dict(rate=30, value=float(v))
            media = dict(OTIO_SCHEMA=schema, target_url_base=url, name_prefix='a-', name_suffix='-pbr.png')
            return dict(OTIO_SCHEMA='Clip.2', name=url, source_range=dict(start_time=time(start), duration=time(count)), media_references=dict(X=media), active_media_reference_key='X')

        def write(*clips):
            path = self.work/'cuts/scene.otio'
            path.parent.mkdir(exist_ok=True)
            path.write_text(json.dumps(dict(tracks=dict(children=[dict(children=clips)]))))
            return path
        path = write(clip('../my%20shot%232/'), clip('../shot-1/', 1, 3))
        self.assertEqual(encode.encode(path, self.work/'film.mp4')['nb_read_frames'], '8')
        encode.subprocess.run(['ffmpeg', '-v', 'error', '-i', self.work/'film.mp4', self.work/'film-%d.png'], check=True)
        seen = []
        for i in range(1, 9):
            with Image.open(self.work/f'film-{i}.png') as picture:
                seen.append(picture.convert('RGB').getpixel((30, 15))[:2])
        # Five green frames, and then the red ones 4 to 6. A video changes colours a little.
        for (red, green), wanted in zip(seen, [(0, 200)]*5+[(120, 0), (150, 0), (180, 0)], strict=True):
            self.assertTrue(abs(red-wanted[0]) < 15 and abs(green-wanted[1]) < 15, seen)
        # The exporter escapes the id of a cut, too.
        spaced = self.work/'c'
        spaced.mkdir()
        for i in range(5):
            shutil.copy(self.frame(i), spaced/f'100% b-{i:05}-pbr.png')
        (spaced/'100% b-pbr.sequence.json').write_text(json.dumps({**self.sequence, 'cutId': '100% b'}))
        named = clip('../c/')
        named['media_references']['X']['name_prefix'] = '100%25%20b-'
        self.assertEqual(encode.encode(write(named), self.work/'spaced.mp4')['nb_read_frames'], '5')
        for words, bad in [('has no frames', clip('', schema='MissingReference.1')), ('needs 6 frames', clip('../shot-1/', 0, 6)), ('no record of a sequence', clip('../nobody/'))]:
            with self.assertRaisesRegex(ValueError, words):
                encode.encode(write(bad), self.work/'other.mp4')
        with self.assertRaisesRegex(ValueError, 'no frames at all'):
            encode.encode(write(), self.work/'other.mp4')

    def test_a_frame_that_changes_meanwhile_stops_it(self):
        read = encode.read

        def late(record):
            found = read(record)
            self.frame(2).write_bytes(self.frame(1).read_bytes())
            return found
        with mock.patch.object(encode, 'read', late), self.assertRaisesRegex(ValueError, 'a-00002-pbr.png has changed'):
            encode.encode(self.record, self.work/'out.mp4')
        self.assertEqual(sorted(p.name for p in self.work.iterdir()), ['shot-1'])

    def test_paths_can_be_relative(self):
        before = os.getcwd()
        self.addCleanup(os.chdir, before)
        os.chdir(self.work)
        encode.encode('shot-1/a-pbr.sequence.json', 'new/out.mp4')
        self.assertTrue((self.work/'new/out.mp4').is_file())

    def test_a_copy_that_fails_while_closing_leaves_nothing(self):
        out, real = self.work/'out.mp4', Path.open

        class Full:
            """The rest of the file only goes to the drive when it is closed."""
            def __init__(self, file):
                self.file = file

            def __enter__(self):
                return self.file

            def __exit__(self, *_):
                self.file.close()
                raise OSError('full')

        def opened(path, mode='r', *args, **more):
            file = real(path, mode, *args, **more)
            return Full(file) if mode == 'xb' else file
        with mock.patch.object(encode.os, 'link', side_effect=PermissionError), mock.patch.object(Path, 'open', opened):
            with self.assertRaisesRegex(OSError, 'full'):
                encode.encode(self.record, out)
        self.assertFalse(out.exists())

    def test_what_is_not_whole_is_refused(self):
        def refused(words, **more):
            with self.assertRaisesRegex(ValueError, words):
                encode.encode(self.record, self.work/'out.mp4', **more)
        refused('2 or more', height=0)
        frames = self.sequence['frames']
        self.sequence['frames'] = {k: v for k, v in frames.items() if k != '4'}
        self.write()
        refused('all of its 5 frames')
        # Two frames that changed places.
        self.sequence['frames'] = {**frames, '0': frames['1'], '1': frames['0']}
        self.write()
        refused('missing or has changed')
        self.sequence['frames'] = frames
        self.write()
        self.frame(2).write_bytes(b'')
        refused('missing or has changed')
        with self.assertRaisesRegex(ValueError, 'no record of a sequence'):
            encode.encode(self.folder, self.work/'out.mp4')


if __name__ == '__main__':
    unittest.main()

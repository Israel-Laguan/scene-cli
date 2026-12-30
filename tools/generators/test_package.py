"""Check what a scene needs from the generated files: slots, masks, bind matrices, sockets and the catalog.

python3 -m unittest generators.test_package

Run it from the `tools` folder. The generator takes about a minute, and needs NumPy and Pillow.
"""
import contextlib
import io
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest import mock

import numpy as np

from generators import gen_canonical_v1 as generator, props
from generators.sample import BODIES, load_asset, made, read_accessor

SKELETON = 'il_teatrino_humanoid_v1'
JOINTS = [name for name, _ in generator.JOINT_ORDER]


class Package(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.out = made()
        cls.catalog = json.loads((cls.out/'catalog.json').read_text())

    def file(self, path):
        """A path of the catalog starts at the assets folder of a project."""
        return self.out.parents[1]/path

    def bodies(self):
        for entry in self.catalog['entries']:
            for quality, package in entry['packages'].items():
                yield entry, quality, package, dict(body=entry['archetype'], quality=quality)

    def skin(self, doc, blob):
        """The joints by name with their inverse binds."""
        [skin] = doc['skins']
        names = [doc['nodes'][i]['name'] for i in skin['joints']]
        return names, read_accessor(doc, blob, skin['inverseBindMatrices'])

    def test_the_catalog_names_files_that_exist(self):
        paths = []

        def walk(value):
            if isinstance(value, dict):
                for v in value.values():
                    walk(v)
            elif isinstance(value, str) and value.startswith('models/'):
                paths.append(value)
            elif isinstance(value, list):
                for v in value:
                    walk(v)

        walk(self.catalog)
        self.assertGreater(len(paths), 250)
        for path in paths:
            self.assertTrue(self.file(path).is_file(), path)
        self.assertEqual({e['archetype'] for e in self.catalog['entries']}, set(BODIES))
        self.assertEqual((self.catalog['default'], self.catalog['entries'][0]['archetype']), ('mannequin', 'adult'))

    def test_bodies_have_the_regions_that_clothes_hide(self):
        for entry, quality, package, which in self.bodies():
            for lod in ('lod0', 'lod1'):
                with self.subTest(**which, lod=lod):
                    doc, blob, _ = load_asset(self.file(package['lods'][lod]))
                    tag = doc['scenes'][0]['extras']['il_teatrino']
                    self.assertEqual((tag['kind'], tag['skeleton'], tag['slots']), ('canonical_humanoid', SKELETON, ['top', 'bottom']))
                    self.assertEqual(set(tag['sockets']), {'hand_r', 'hand_l', 'head_top'})
                    meshes = {n['name'] for n in doc['nodes'] if 'mesh' in n}
                    self.assertLessEqual({f'body_{part}' for part in ('head', 'hands', *tag['body_mask_groups'])}, meshes)
                    names, binds = self.skin(doc, blob)
                    self.assertEqual(names, JOINTS)
                    for node in (n for n in doc['nodes'] if n.get('name') in JOINTS):
                        self.assertEqual((node.get('rotation', [0, 0, 0, 1]), node.get('scale', [1, 1, 1])), ([0, 0, 0, 1], [1, 1, 1]))
                    # Identity rest frames leave only the place of each joint in its bind.
                    np.testing.assert_allclose(binds.reshape(-1, 4, 4)[:, :3, :3], np.broadcast_to(np.eye(3), (17, 3, 3)), atol=1e-7)

    def test_clothes_fit_their_own_body(self):
        for entry, quality, package, which in self.bodies():
            body, blob, _ = load_asset(self.file(package['lods']['lod0']))
            tag = body['scenes'][0]['extras']['il_teatrino']
            joints, binds = self.skin(body, blob)
            self.assertEqual(set(package.get('garments', entry['garments'])), {'tunic', 'jacket', 'shorts', 'trousers'})
            for variant, path in package.get('garments', entry['garments']).items():
                with self.subTest(**which, garment=variant):
                    doc, data, _ = load_asset(self.file(path))
                    worn = doc['scenes'][0]['extras']['il_teatrino']
                    self.assertEqual((worn['kind'], worn['skeleton'], worn['archetype'], worn['variant']), ('garment', SKELETON, entry['archetype'], variant))
                    self.assertIn(worn['slot'], tag['slots'])
                    self.assertTrue(worn['hide_body_regions'])
                    self.assertLessEqual(set(worn['hide_body_regions']), set(tag['body_mask_groups']))
                    names, own = self.skin(doc, data)
                    self.assertEqual(names, joints)
                    np.testing.assert_array_equal(own, binds)
                    # A body and its clothes change shape together. Hair and faces are not clothes.
                    shapes = set(tag.get('morph_targets', [])) & {'body_slim', 'body_heavy', 'muscularity', 'waist_narrow', 'bust'}
                    for mesh in doc['meshes']:
                        self.assertLessEqual(shapes, set(mesh.get('extras', {}).get('targetNames', [])))

    def test_clothes_of_one_body_do_not_bind_to_another(self):
        garments = [self.skin(*load_asset(self.file(e['garments']['tunic']))[:2])[1] for e in self.catalog['entries']]
        for i, a in enumerate(garments):
            for b in garments[i+1:]:
                # More than the tolerance of `crates/ragatta-core/src/assembly.rs`.
                self.assertGreater(np.abs(a-b).max(), 1e-3)


class Files(unittest.TestCase):
    """How the generator treats folders. A stub stands in for the slow part."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def test_a_folder_of_something_else_is_refused(self):
        kept = self.root/'highpoly/mine.glb'
        kept.parent.mkdir()
        kept.write_bytes(b'mine')
        for catalog in (None, '[]', '{"skeleton": "other"}', 'not JSON'):
            if catalog:
                (self.root/'catalog.json').write_text(catalog)
            with self.assertRaisesRegex(ValueError, 'holds other files'):
                generator.prepare(self.root)
            self.assertEqual(kept.read_bytes(), b'mine')

    def test_a_second_run_keeps_models_added_beside_the_package(self):
        (self.root/'catalog.json').write_text(json.dumps(dict(skeleton=SKELETON)))
        (self.root/'canonical_mine.glb').write_bytes(b'mine')
        (self.root/'hair').mkdir()
        (self.root/'hair/hair_old.glb').write_bytes(b'old')
        generator.prepare(self.root)
        self.assertEqual(sorted(p.name for p in self.root.iterdir()), ['canonical_mine.glb', 'catalog.json'])

    def test_an_unknown_body_stops_before_anything_is_written(self):
        with contextlib.redirect_stderr(io.StringIO()) as said, mock.patch.object(generator, 'prepare') as prepare, self.assertRaises(SystemExit):
            generator.main(['--out', str(self.root/'new'), '--body', 'dragon'])
        prepare.assert_not_called()
        self.assertIn('no body is called dragon', said.getvalue())

    def test_props_say_which_hand_holds_them(self):
        props.build(self.root)
        for path, size in (('canonical/prop_baton.glb', [.045, .045, .405]), ('rocketbox/acting_phone.glb', [.072, .0145, .146])):
            with self.subTest(prop=path):
                data = (self.root/path).read_bytes()
                self.assertEqual(struct.unpack_from('<4sII', data), (b'glTF', 2, len(data)))
                doc, blob, _ = load_asset(self.root/path)
                tag = doc['scenes'][0]['extras']['il_teatrino']
                self.assertEqual((tag['kind'], tag['socket']), ('prop', 'hand_r'))
                places = np.concatenate([read_accessor(doc, blob, p['attributes']['POSITION']) for m in doc['meshes'] for p in m['primitives']])
                np.testing.assert_allclose(np.ptp(places, axis=0), size, atol=1e-6)


if __name__ == '__main__':
    unittest.main()

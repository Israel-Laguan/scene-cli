"""The generated package that the tests measure, made once for all of them."""
import atexit
import contextlib
import functools
import io
from pathlib import Path
import sys
import tempfile

from generators import gen_canonical_v1 as generator

# The motion adapters already read GLB files.
sys.path.append(str(Path(__file__).resolve().parents[1]/'import'))
from rocketbox.gltf import load_asset, read_accessor  # noqa: E402, F401

# A thin, a wide, a small and a bent body beside the plain one.
BODIES = ['adult', 'chibi', 'pot_belly', 'hunchback', 'female_herculean']


@functools.cache
def made():
    """The `models/canonical` folder. Hair and faces fit the adult, so a few bodies are enough for them too."""
    folder = tempfile.TemporaryDirectory()
    atexit.register(folder.cleanup)
    out = Path(folder.name)/'models/canonical'
    with contextlib.redirect_stdout(io.StringIO()):
        generator.generate(out, BODIES)
    return out

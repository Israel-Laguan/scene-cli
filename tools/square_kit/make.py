"""The kit of the old squares as GLB files. The plan is in tools/city_kit/OLD_SQUARES.md.

Needs numpy, scipy, pillow and the font DejaVu Sans Bold. From the repository root:
    python tools/square_kit/make.py target/square_kit [NAME...]
"""
import importlib

from old import COARSE, run

PIECES = {}
for part in ('churches', 'square', 'row', 'sellers'):
    PIECES.update(importlib.import_module(part).PIECES)

if __name__ == '__main__':
    run(PIECES, COARSE)

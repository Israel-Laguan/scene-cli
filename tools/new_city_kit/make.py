"""The second street kit, for New Las Flores, as GLB files. The plan is in tools/city_kit/NEW_CITY.md.

Needs numpy, scipy, pillow and the font DejaVu Sans Bold. From the repository root:
    python tools/new_city_kit/make.py target/new_city_kit [NAME...]
"""
from pathlib import Path
import sys

from base import COARSE, run
import cable_car
import bus_line
import street_level
import tower
import plaza
import market
import public
import living
import crossings
import edges

PIECES = {**cable_car.PIECES, **bus_line.PIECES, **street_level.PIECES, **tower.PIECES, **plaza.PIECES,
          **market.PIECES, **public.PIECES, **living.PIECES, **crossings.PIECES, **edges.PIECES}

if __name__ == '__main__':
    names = sys.argv[2:]
    if not names or 'glow-tree' in names:
        plaza.glow_tree(Path(sys.argv[1]))
        names = [n for n in names if n != 'glow-tree']
    if names or len(sys.argv) == 2:
        sys.argv[2:] = names
        run(PIECES, COARSE)

"""The second street kit, for New Las Flores, as GLB files. The plan is in tools/city_kit/NEW_CITY.md.

Needs numpy, scipy, pillow and the font DejaVu Sans Bold. From the repository root:
    python tools/new_city_kit/make.py target/new_city_kit [NAME...]
"""
from base import COARSE, run
import cable_car
import bus_line
import street_level

PIECES = {**cable_car.PIECES, **bus_line.PIECES, **street_level.PIECES}

if __name__ == '__main__':
    run(PIECES, COARSE)

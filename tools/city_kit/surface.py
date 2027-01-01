"""Colour, wear and relief of the street kit, made from numbers alone. No photo goes into a texture.

Every pattern repeats after 3 m, so a piece meets its neighbour without a seam in the paint.
"""
import numpy as np
from scipy import ndimage

PERIOD, SIZE = 3.0, 1024


def rgb(text):
    return np.array([int(text[i:i+2], 16) for i in (1, 3, 5)], float)/255


WALL, WALL_OLD, TRIM = rgb('#7c9c96'), rgb('#aaa08a'), rgb('#bfb8a5')
BASE, BASE_OLD = rgb('#4f2422'), rgb('#3a5560')
RENDER, CONCRETE, BRICK = rgb('#8f877b'), rgb('#8d8a81'), rgb('#a8694f')
SHUTTER, SHUTTER_OLD, ZINC, RUST = rgb('#a87020'), rgb('#2c5073'), rgb('#8f9496'), rgb('#7c3f22')
CURB, DUST, SOOT = rgb('#b88a28'), rgb('#9c8f7a'), rgb('#2f2b27')
GLASS, FRAME, IRON = rgb('#26332f'), rgb('#4b4038'), rgb('#3a3634')


def smooth(x, a, b):
    t = np.clip((x-a)/(b-a), 0, 1)
    return t*t*(3-2*t)


def mix(a, b, t):
    return a+(b-a)*np.asarray(t)[..., None]


class Patterns:
    """Noise tiles of 3 x 3 m with values from 0 to 1, evenly spread."""
    def __init__(self, seed=7):
        self.rng, self.tiles = np.random.default_rng(seed), {}
        fx, fy = np.meshgrid(np.fft.fftfreq(SIZE)*SIZE, np.fft.fftfreq(SIZE)*SIZE)
        make = lambda power, low, high, sx=1, sy=1: self.noise(np.hypot(fx*sx, fy*sy), power, low, high)
        self.tiles['cloud'] = make(1.6, 1, 12)
        self.tiles['blotch'] = make(1.5, 3, 200)
        self.tiles['chip'] = make(1.25, 5, 400)
        self.tiles['grain'] = make(.3, 60, 512)
        self.tiles['crack'] = make(1.7, 2, 160)
        self.tiles['streak'] = make(1.0, 8, 400, 1, 14)
        self.tiles['brush'] = make(.9, 20, 512, 9, 1)
        # Spots of gum, oil and small stones.
        spots = np.full((SIZE, SIZE), 1.0)
        for x, y, r in zip(self.rng.integers(0, SIZE, 60), self.rng.integers(0, SIZE, 60), self.rng.uniform(1.5, 5, 60)):
            dy, dx = np.ogrid[:SIZE, :SIZE]
            dx, dy = (np.minimum(abs(dx-x), SIZE-abs(dx-x)), np.minimum(abs(dy-y), SIZE-abs(dy-y)))
            spots = np.minimum(spots, np.hypot(dx, dy)/r/2)
        self.tiles['spot'] = spots

    def noise(self, f, power, low, high):
        f = np.where(f == 0, np.inf, f)
        wave = np.fft.fft2(self.rng.standard_normal((SIZE, SIZE)))*np.where((f >= low) & (f <= high), f**-power, 0)
        out = np.fft.ifft2(wave).real
        return (np.argsort(np.argsort(out, axis=None))/out.size).reshape(out.shape)

    def __call__(self, name, a, b, scale=1):
        """`scale` is a whole number, so the pattern still repeats after 3 m."""
        at = [np.mod(c*scale/PERIOD, 1)*SIZE for c in (b, a)]
        return ndimage.map_coordinates(self.tiles[name], at, order=1, mode='grid-wrap')


class Spots:
    """The texels of one material: where they are (s along the wall, d into it, z up), which way they look, and what is near."""
    def __init__(self, patterns, s, d, z, n, ao, edge, notes):
        self.p, self.s, self.d, self.z, self.n, self.ao, self.edge, self.notes = patterns, s, d, z, n, ao, edge, notes
        up, side = abs(n[:, 2]) > .6, abs(n[:, 0]) > .7
        self.a, self.b = np.where(side & ~up, d, s), np.where(up, d, z)
        self.up = smooth(n[:, 2], .5, .9)
        self.height = np.zeros(len(s))
        self.rough, self.metal = np.full(len(s), .9), np.zeros(len(s))

    def at(self, name, scale=1, shift=0):
        return self.p(name, self.a+shift, self.b+shift*.7, scale)

    def drips(self):
        """Dark water marks that start under each ledge: (first s, last s, height, length)."""
        out = np.zeros(len(self.s))
        for a, b, top, length in self.notes.get('ledges', ()):
            below = top-self.z
            inside = smooth(self.s, a-.02, a+.03)*(1-smooth(self.s, b-.03, b+.02))
            ends = np.exp(-np.minimum(abs(self.s-a), abs(self.s-b))/.12)
            reach = length*(.15+.85*self.p('streak', self.s, self.z*0+top, 1)**2+.5*ends)*(.5+.8*self.p('cloud', self.s, self.z*0+top))
            fall = np.where(below > -.005, np.clip(1-below/reach, 0, 1), 0)
            out = np.maximum(out, inside*fall*(.35+.65*smooth(self.p('streak', self.s, self.z), .35, .85)+.3*ends))
        return np.clip(out, 0, 1)*(1-self.up)

    def grime(self, colour, drip=.55, dust=.5):
        colour = mix(colour, SOOT, self.drips()*drip)
        corner = np.clip(1-self.ao, 0, 1)
        colour = mix(colour, SOOT*1.3, np.clip(corner*1.1-.15, 0, .6)*(.5+.5*self.at('blotch')))
        return mix(colour, DUST, self.up*dust*(.6+.4*self.at('blotch')))


def render_wall(t):
    """Old paint on cement render: faded, patched and chipped, with a darker band at the foot of a ground floor."""
    cloud, chip, grain = t.at('cloud'), t.at('chip'), t.at('grain')
    top, old = WALL*np.ones((len(t.s), 3)), WALL_OLD
    top = mix(top, WALL*.5+.5*rgb('#d5ddd6'), smooth(cloud, .2, 1)*.4+.15*t.z/3)
    # Someone covered a part with paint that is almost the same.
    top = mix(top, WALL*rgb('#e9f6ee')*.93, smooth(t.at('cloud', 1, 1.3), .62, .68)*.22)
    base = np.zeros(len(t.s))
    if t.notes.get('ground'):
        line = .9+.012*(t.p('streak', t.s, t.s*0)-.5)
        base = 1-smooth(t.z, line-.003, line+.003)
        top = mix(top, mix(BASE*np.ones_like(top), BASE*1.35+.05, smooth(cloud, .4, 1)*.6), base)
        old = mix(np.broadcast_to(WALL_OLD, top.shape), BASE_OLD, base)
    top *= (.965+.07*t.at('brush', 2))[:, None]
    damp = np.exp(-t.z/.3) if t.notes.get('ground') else 0
    wear = chip+.16*np.clip(t.edge*3, 0, 1)+.2*damp+.26*(t.at('cloud', 1, 2.1)-.62)+.06*t.drips()
    first, second = smooth(wear, .935, .945), smooth(wear, .972, .98)
    colour = mix(top, old*(.94+.1*grain[:, None]), first)
    colour = mix(colour, RENDER*(.82+.3*grain[:, None]), second)
    # Fine cracks, mostly out of the corners of openings.
    near = np.full(len(t.s), .12)
    for s, z in t.notes.get('corners', ()):
        near = np.maximum(near, np.exp(-np.hypot(t.s-s, t.z-z)/.28))
    crack = (1-smooth(abs(t.at('crack')-.5), .0015, .006))*smooth(near*t.at('blotch', 1, .4), .12, .3)
    colour = mix(colour, SOOT, crack*.6)
    t.height += -.0006*first-.0013*second+.0003*(t.at('grain', 2)-.5)+.0012*(t.at('blotch')-.5)-.0015*crack
    t.rough[:] = .88+.08*second-.05*first
    return t.grime(colour)


def trim(t):
    """Bands, sills and slab edges: cream paint on cast concrete."""
    chip, grain = t.at('chip', 1, .8), t.at('grain')
    colour = TRIM*(.9+.14*t.at('cloud', 1, .5)[:, None])
    bare = smooth(chip+.13*np.clip(t.edge*3, 0, 1)+.1*(t.n[:, 2] < -.6), .88, .9)
    colour = mix(colour, CONCRETE*(.75+.35*grain[:, None]), bare)
    under = smooth(-t.n[:, 2], .6, .9)
    colour = mix(colour, SOOT*1.6, under*.35*t.at('blotch', 1, .2))
    t.height += -.0014*bare+.0006*(grain-.5)
    return t.grime(colour, .6, .75)


def shutter(t):
    """Layers of paint on galvanised slats. It goes first from the crowns, and the bottom is dusty and rusty."""
    chip, grain, blotch = t.at('chip', 2), t.at('grain'), t.at('blotch')
    crown = smooth(-t.n[:, 1], .9, .99)
    low = np.exp(-t.z/.35)
    colour = mix(SHUTTER*np.ones((len(t.s), 3)), SHUTTER*.6+.4*rgb('#c4ae82'), .25+.5*smooth(t.at('cloud'), .3, 1)*.8)
    colour *= (.93+.12*t.at('streak'))[:, None]
    hand = np.exp(-((t.z-1.05)/.35)**2-(t.s/.55)**2)
    wear = chip+.06*crown+.16*low+.10*hand+.22*(t.at('cloud', 1, .9)-.6)
    first, second = smooth(wear, .93, .945), smooth(wear, .955, .97)
    colour = mix(colour, SHUTTER_OLD, first)
    colour = mix(colour, ZINC*(.85+.25*grain[:, None]), second)
    rust = smooth(wear+.10*blotch+.12*low, 1.03, 1.1)
    colour = mix(colour, mix(RUST*np.ones_like(colour), rgb('#a8592c'), grain*.7), rust)
    run = low**.5*smooth(t.at('streak', 1, .6), .72, .95)*.35
    colour = mix(colour, RUST, run)
    colour = mix(colour, DUST, np.clip(.55*smooth(1-t.z, 0, 1)*(.4+.6*blotch)+.35*smooth(t.n[:, 2], .1, .5), 0, .7))
    t.height += -.0004*first-.0003*second+.0008*rust*grain+.010*(smooth(t.p('cloud', t.s, t.z, 2), 0, 1)-.5)*np.exp(-((t.z-.6)/.45)**2)
    t.rough[:] = .55+.25*rust+.2*smooth(1-t.z, 0, 1)-.1*second
    t.metal[:] = np.clip(.75*second-rust, 0, 1)
    return t.grime(colour, .4, .5)


def iron(t):
    grain, chip = t.at('grain'), t.at('chip', 3)
    rust = smooth(chip+.1*np.exp(-t.z/.3), .72, .86)
    t.rough[:] = .6+.25*rust
    t.metal[:] = .25*(1-rust)
    t.height += .0006*rust*grain
    return mix(IRON*(.9+.2*grain[:, None]), RUST*(.8+.5*grain[:, None]), rust)


def frame(t):
    t.rough[:] = .5
    return mix(FRAME*(.9+.2*t.at('grain')[:, None]), DUST, .15+.5*t.up)


def glass(t):
    dust = smooth(t.at('cloud'), .3, 1)*.35+.25*t.p('streak', t.s, t.z)*smooth(t.at('blotch'), .4, 1)
    t.rough[:] = .12+.5*dust
    return mix(GLASS*np.ones((len(t.s), 3)), DUST, dust*.55)


def paving(t):
    """Cast slabs of 1.5 m with tooled joints, each in its own grey."""
    grain, blotch = t.at('grain'), t.at('blotch')
    i, j = (np.floor(np.mod(c, PERIOD)/1.5).astype(int) for c in (t.a, t.b))
    tone = np.array([[1.0, .93], [.9, 1.04]])[i, j]
    joint = np.minimum(*(abs(np.mod(c+.75, 1.5)-.75) for c in (t.a, t.b)))
    groove = (1-smooth(joint, .003, .008))*t.up
    crack = (1-smooth(abs(t.at('crack', 1, .3)-.5), .001, .006))*smooth(t.at('cloud', 1, 1.7), .55, .75)
    colour = CONCRETE*(tone*(.86+.2*blotch+.1*(grain-.5)))[:, None]
    colour *= (.9+.2*t.at('grain', 3))[:, None]
    colour = mix(colour, SOOT*1.4, (1-smooth(t.at('spot'), .6, 1))*.5)
    colour = mix(colour, SOOT, np.clip(groove*.65+crack*.7, 0, .85))
    colour = mix(colour, DUST, .28*smooth(t.at('cloud', 1, .9), .3, .9))
    t.height += -.004*groove-.002*crack+.0003*(t.at('grain', 3)-.5)+.0012*(blotch-.5)
    t.rough[:] = .93
    return colour


def curb(t):
    """Yellow paint that tyres have worn, and broken edges."""
    grain, chip = t.at('grain'), t.at('chip', 1, 1.1)
    low = 1-smooth(t.z, 0, .1)
    bare = smooth(chip+.25*np.clip(t.edge*3, 0, 1)+.1*low+.08*(t.at('cloud', 1, .6)-.5), .72, .78)
    colour = mix(CURB*(.85+.2*t.at('blotch')[:, None]), CONCRETE*(.7+.5*grain[:, None]), bare)
    scuff = smooth(-t.n[:, 1], .5, .9)*smooth(t.at('blotch', 1, .5), .35, .9)
    colour = mix(colour, SOOT, .45*scuff+.35*low)
    joint = 1-smooth(abs(np.mod(t.a+.5, 1)-.5), .003, .007)
    colour = mix(colour, SOOT, joint*.7)
    t.height += -.0009*bare+.0004*bare*(t.at('grain', 3)-.5)-.004*joint
    return mix(colour, DUST, .3*t.up)


KINDS = dict(wall=render_wall, trim=trim, shutter=shutter, iron=iron, frame=frame, glass=glass, paving=paving, curb=curb)

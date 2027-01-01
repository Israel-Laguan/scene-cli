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
RENDER, CONCRETE, BRICK = rgb('#8f877b'), rgb('#8d8a81'), rgb('#8f5d48')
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
        self.rough, self.metal, self.glow = np.full(len(s), .9), np.zeros(len(s)), None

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
    rust = smooth(chip+.05*np.exp(-t.z/.3), .78, .92)
    t.rough[:] = .6+.25*rust
    t.metal[:] = .25*(1-rust)
    t.height += .0006*rust*grain
    return mix(IRON*(.9+.2*grain[:, None]), RUST*(.65+.35*grain[:, None]), rust)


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


# The wall colours of a building: (wall, wall before, foot, foot before, shutter, shutter before).
PAINTS = {
    'turquoise': ('#7c9c96', '#aaa08a', '#4f2422', '#3a5560', '#a87020', '#2c5073'),
    'rose': ('#a8807a', '#a79f84', '#2f4656', '#7a6a4a', '#2f567c', '#7d7a70'),
    'ochre': ('#b08f4e', '#8c9a90', '#4b5a4a', '#7c3c30', '#3f6b5c', '#a8763a'),
    'lime': ('#b9b5a4', '#9fb0b0', '#7a4a34', '#4b5f66', '#6b3a35', '#8f8a78'),
    'sky': ('#7f9fb8', '#b5a78c', '#3c4a5c', '#8a6a3e', '#8a8f92', '#3f5f7a'),
}


def set_paint(name):
    for key, value in zip(('WALL', 'WALL_OLD', 'BASE', 'BASE_OLD', 'SHUTTER', 'SHUTTER_OLD'), PAINTS[name]):
        globals()[key] = rgb(value)


def courses(a, b, long, high, gap, shift=.5):
    """A bond of bricks or tiles: how deep in a joint (0 to 1), and a steady random number for each one."""
    row = np.floor(b/high)
    a = a+long*shift*np.mod(row, 2)
    column = np.floor(a/long)
    near = np.minimum(np.minimum(np.mod(a, long), long-np.mod(a, long)), np.minimum(np.mod(b, high), high-np.mod(b, high)))
    each = np.mod(np.sin(np.mod(column, round(PERIOD/long))*12.9898+np.mod(row, round(PERIOD/high))*78.233)*43758.5453, 1)
    return 1-smooth(near, gap*.4, gap*.9), each


def asphalt(t):
    """Old road: polished wheel paths, repairs, cracks, and paint that tyres have worn away."""
    fine, cloud, blotch = t.at('grain', 3), t.at('cloud'), t.at('blotch')
    grey = .275+.03*(cloud-.5)+.035*(blotch-.5)+.15*(fine-.5)
    path = np.zeros(len(t.s))
    for y in t.notes.get('lanes', ()):
        for side in (-.78, .78):
            path = np.maximum(path, np.exp(-((t.d-y-side)/.28)**2))
    grey += .045*path
    repair = np.zeros(len(t.s))
    for x0, x1, y0, y1 in t.notes.get('repairs', ()):
        wob = .012*(t.at('blotch', 2)-.5)
        inside = np.minimum.reduce([t.s-x0, x1-t.s, t.d-y0, y1-t.d])+wob
        on = smooth(inside, 0, .008)
        repair = np.maximum(repair, on)
        grey = grey*(1-on)+on*(.19+.1*(fine-.5)+.03*(blotch-.5))
        grey -= .1*np.exp(-(inside/.012)**2)
    crack = (1-smooth(abs(t.at('crack')-.5), .0015, .007))*smooth(t.at('cloud', 1, 1.1), .45, .7)*(1-repair)
    colour = grey[:, None]*rgb('#fffaf0')
    paint = np.zeros(len(t.s))
    for x0, x1, y0, y1 in t.notes.get('paint', ()):
        inside = np.minimum.reduce([t.s-x0, x1-t.s, t.d-y0, y1-t.d])+.008*(t.at('chip', 2)-.5)
        paint = np.maximum(paint, smooth(inside, 0, .004))
    gone = smooth(t.at('chip', 1, .7)+.3*path+.18*(cloud-.5), .6, .78)
    paint = paint*(1-gone)*(1-crack)
    colour = mix(colour, rgb('#aeaa9c')*(.85+.2*fine[:, None]), paint*.92)
    colour = mix(colour, SOOT, crack*.75)
    if t.notes.get('dusty'):
        edge = smooth(abs(t.d)+.35*(blotch-.5), 2.35, 3.0)
        colour = mix(colour, DUST*.9, edge*.55)
    t.height += .0011*(fine-.5)+.003*(blotch-.5)+.003*repair+.0006*paint-.004*crack
    t.rough[:] = .92-.12*path
    return colour


def raw(t):
    """Cast concrete with the marks of its boards."""
    grain, blotch = t.at('grain', 2), t.at('blotch')
    side = abs(t.n[:, 2]) < .5
    board = (1-smooth(abs(np.mod(t.b+.1, .2)-.1), .001, .004))*side
    holes = smooth(t.at('chip', 2), .955, .97)
    colour = CONCRETE*(.86+.2*blotch+.1*(grain-.5)+.05*(t.at('cloud')-.5))[:, None]
    colour = mix(colour, SOOT, np.clip(board*.25+holes*.45, 0, 1))
    t.height += .0006*(grain-.5)-.0012*board-.0025*holes+.001*(blotch-.5)
    return t.grime(colour, .5, .45)


def screed(t):
    """A roof that people walk on: thin cement, dust, old stains and cracks."""
    grain, blotch, cloud = t.at('grain', 2), t.at('blotch'), t.at('cloud', 1, .4)
    crack = (1-smooth(abs(t.at('crack', 1, 1.5)-.5), .001, .006))*smooth(cloud, .4, .7)
    colour = CONCRETE*(.82+.22*blotch+.1*(grain-.5))[:, None]
    colour = mix(colour, DUST, .2+.2*smooth(t.at('cloud', 1, 1.9), .1, 1))
    colour = mix(colour, SOOT*1.5, .18*smooth(t.at('blotch', 1, 1.2), .7, 1))
    colour = mix(colour, SOOT, crack*.7)
    t.height += .0006*(grain-.5)+.002*(blotch-.5)-.003*crack
    return colour


def brick(t):
    """Solid bricks of 24 x 9 cm. Nobody cleaned the mortar off."""
    joint, each = courses(t.a+.004*(t.at('blotch')-.5), t.b+.004*(t.at('blotch', 1, .7)-.5), .25, .1, .011)
    grain, chip = t.at('grain', 2), t.at('chip')
    colour = BRICK*(.72+.4*each+.16*(grain-.5))[:, None]
    colour = mix(colour, rgb('#6e4237'), .5*smooth(each, .8, .85))
    smear = smooth(chip+.25*joint+.12*(t.at('cloud', 1, 1.2)-.5), .83, .93)
    colour = mix(colour, rgb('#8a8378')*(.85+.25*grain[:, None]), np.maximum(joint*.95, smear*.75))
    salt = np.exp(-t.z/.35)*smooth(t.at('blotch', 1, .3), .55, .85)*.5
    colour = mix(colour, rgb('#c9c4b8'), salt)
    t.height += -.006*joint*(1-.6*smear)+.0012*(grain-.5)+.002*(each-.5)
    return t.grime(colour, .45, .5)


def pavers(t):
    """Blocks of 20 x 10 cm in two faded colours, with sand in the joints. A few were replaced."""
    joint, each = courses(t.a, t.b, .2, .1, .004)
    grain = t.at('grain', 2)
    colour = mix(rgb('#8a6a5e')*np.ones((len(t.s), 3)), rgb('#8f897c'), (np.mod(np.floor(t.b/.1), 6) < 3).astype(float))
    colour = mix(colour, rgb('#6f7377'), smooth(each, .95, .955))*(.84+.26*each+.14*(grain-.5))[:, None]
    colour = mix(colour, DUST, .3*t.at('cloud')+.45*joint)
    colour = mix(colour, SOOT*1.4, (1-smooth(t.at('spot'), .6, 1))*.4)
    t.height += -.004*joint+.0008*(grain-.5)+.0025*(each-.5)
    return colour


def energy(t):
    """Floor tiles that turn steps into power. Scratched, and only their rim is lit."""
    grain = t.at('grain', 2)
    scratch = smooth(t.at('brush', 2), .9, .97)
    colour = rgb('#2c3a42')*(.85+.2*grain[:, None])
    colour = mix(colour, DUST, .2+.3*t.at('cloud')*t.up+.25*scratch)
    rim = smooth(t.edge, .03, .2)*t.up
    t.glow = rgb('#4fb6c4')*(.55*rim)[:, None]
    t.rough[:] = .35+.3*t.at('blotch')
    t.height += -.0004*scratch
    return mix(colour, rgb('#7fb9c0'), .5*rim)


def glazed(t):
    """White wall tiles of 15 cm with dark grout. Some are chipped, and some came from another box."""
    joint, each = courses(t.a, t.b-.1, .15, .15, .007, 0)
    chip = smooth(t.at('chip', 2)+.35*np.clip(t.edge*3, 0, 1), .95, .97)
    colour = rgb('#b9b6a9')*(.9+.12*each)[:, None]
    colour = mix(colour, rgb('#9fb0ac'), smooth(each, .93, .935)*.8)
    low = np.exp(-np.maximum(t.z-.1, 0)/.2)
    colour = mix(colour, rgb('#6f5f4c'), .3*low*t.at('blotch')+.12*t.at('streak'))
    colour = mix(colour, rgb('#4f4a42'), joint*(.45+.3*low))
    colour = mix(colour, rgb('#8c6a55'), chip*.8)
    t.height += -.0015*joint-.002*chip
    t.rough[:] = .18+.6*joint+.3*low+.5*chip
    return t.grime(colour, .3, .15)


def steel(t):
    """A worn work top."""
    scratch = t.at('brush', 2)
    t.rough[:] = .32+.3*scratch+.15*t.at('blotch')
    t.metal[:] = .85
    return mix(rgb('#8d9092')*(.85+.2*scratch[:, None]), rgb('#6a5a48'), .25*smooth(t.at('blotch'), .6, 1))


def painted_steel(colour):
    def make(t):
        grain, wear = t.at('grain'), t.at('chip', 3)+.1*np.clip(t.edge*3, 0, 1)+.22*np.exp(-t.z/.15)
        first, rust = smooth(wear, .9, .93), smooth(wear, .96, 1.0)
        out = mix(rgb(colour)*(.85+.2*t.at('cloud')[:, None]), rgb('#8b8a82'), first*.7)
        out = mix(out, RUST*(.8+.5*grain[:, None]), rust)
        t.rough[:] = .5+.35*rust
        t.height += -.0003*first+.0006*rust*grain
        return t.grime(out, .3, .55)
    return make


def rebar(t):
    grain = t.at('grain', 3)
    t.rough[:], t.metal[:] = .85, .2
    return mix(RUST*(.5+.3*grain[:, None]), rgb('#6e4230'), smooth(t.at('blotch', 2), .4, .9)*.7)


def zinc(t):
    """Corrugated sheet: dull zinc, with rust from the cut edges and the screws."""
    grain, blotch = t.at('grain'), t.at('blotch')
    rust = smooth(t.at('chip', 1, .5)+.25*(t.at('cloud', 1, .5)-.5)+.12*np.clip(t.edge, 0, 1), .8, .97)
    colour = ZINC*(.8+.2*blotch+.1*(grain-.5))[:, None]
    colour = mix(colour, RUST*(.9+.4*grain[:, None]), rust*.85)
    t.rough[:] = .55+.3*rust
    t.metal[:] = .6*(1-rust)
    return mix(colour, DUST, .35*t.up)


def clear(t):
    """A plastic sheet that lets in light, yellow with age."""
    t.rough[:] = .5
    colour = mix(rgb('#b5ab86')*np.ones((len(t.s), 3)), rgb('#7d6f4f'), .6*smooth(t.at('blotch'), .4, 1))
    t.glow = rgb('#b5ab86')*.1*(1-.6*t.at('blotch'))[:, None]
    return colour


def plastic(t):
    """A black tank that the sun has turned chalky."""
    colour = mix(rgb('#25272b')*np.ones((len(t.s), 3)), rgb('#6d6e6e'), .25+.35*smooth(t.n[:, 0]-t.n[:, 1], -.3, 1.2)*t.at('cloud'))
    t.rough[:] = .55+.2*t.at('blotch')
    t.height += .0006*(t.at('blotch')-.5)
    return mix(colour, DUST, np.clip(.75*smooth(t.n[:, 2], .15, .8)+.25*t.at('streak')*t.at('blotch'), 0, .85))


def pvc(t):
    t.rough[:] = .5
    return mix(rgb('#8f9290')*(.92+.12*t.at('blotch')[:, None]), SOOT*1.5, .3*smooth(t.at('blotch', 1, .7), .6, .95))


def rubber(t):
    t.rough[:] = .7
    return mix(rgb('#232323')*np.ones((len(t.s), 3)), DUST, .2+.25*t.up)


def rope(t):
    return rgb('#8a7d62')*(.75+.45*t.at('grain', 3)[:, None])


def wood(t):
    """Rough boards."""
    along, grain = t.at('brush'), t.at('grain')
    t.height += .0008*(along-.5)
    return mix(rgb('#86694a')*(.6+.6*along[:, None]), rgb('#8b867b'), .35+.3*t.at('cloud'))*(.92+.12*grain[:, None])


def door(t):
    """Thick green paint on wood, gone around the lock and at the foot."""
    along = t.at('streak', 2)
    lock = np.exp(-((t.z-1.1)/.25)**2-((t.s-.36)/.12)**2)
    wear = t.at('chip', 2)+.14*np.clip(t.edge*3, 0, 1)+.2*np.exp(-(t.z-.15)/.18)+.2*lock
    first, second = smooth(wear, .93, .95), smooth(wear, .99, 1.02)
    colour = mix(rgb('#2f5348')*(.85+.2*t.at('cloud')[:, None]), rgb('#7d8a7c'), first)
    colour = mix(colour, rgb('#7a5b3e')*(.7+.5*along[:, None]), second)
    t.height += -.0005*first-.0005*second+.0004*(along-.5)
    t.rough[:] = .6+.25*second
    return t.grime(colour, .4, .5)


def tarp(t):
    """Woven plastic, blue once."""
    fold = t.at('cloud', 2, .3)
    weave = .5+.5*np.sin(t.a*2*np.pi/.006)*np.sin(t.b*2*np.pi/.006)
    colour = mix(rgb('#3d6f93')*np.ones((len(t.s), 3)), rgb('#8fa3ab'), .3+.2*smooth(t.at('cloud'), 0, 1)*np.maximum(t.up, .3))
    colour = mix(colour, rgb('#a9a89c'), .8*smooth(abs(np.mod(t.a+.05, 1.5)-.05), .012, .008))
    colour *= (.95+.06*weave)[:, None]
    colour = mix(colour, DUST, t.up*.35*smooth(t.at('blotch'), .4, 1))
    t.height += .004*(fold-.5)+.0015*(t.at('blotch')-.5)
    t.rough[:] = .6
    return colour


def cloth(t):
    """A checked plastic table cloth."""
    check = (np.mod(np.floor(t.a/.05), 2)+np.mod(np.floor(t.b/.05), 2))/2
    colour = mix(rgb('#b5b0a2')*np.ones((len(t.s), 3)), rgb('#8a3230'), check*.9)
    t.height += .003*(t.p('streak', t.a, t.b*0)-.5)*(1-t.up)
    t.rough[:] = .4
    return mix(colour, SOOT*1.5, .15*t.at('blotch')+.25*np.exp(-np.maximum(t.z-.3, 0)/.08))


def produce(one, two):
    def make(t):
        each = np.mod(np.sin(np.floor(t.s/.095)*12.9898+np.floor((t.d+.02)/.095)*78.233)*43758.5453, 1)
        t.rough[:] = .45
        return mix(rgb(one)*np.ones((len(t.s), 3)), rgb(two), each)*(.85+.25*t.at('blotch', 2)[:, None])
    return make


def letters():
    """MERCADO, one letter per line, in the free letters that come with Pillow."""
    from PIL import Image, ImageDraw, ImageFont
    image = Image.new('L', (256, 1024))
    draw, font = ImageDraw.Draw(image), ImageFont.load_default(132)
    for i, letter in enumerate('MERCADO'):
        draw.text((128, 78+i*145), letter, 255, font, anchor='mm', stroke_width=5)
    return np.asarray(image, float)/255


def sign(t):
    """Yellowed plastic over old tubes. One tube is dead."""
    u, v = (t.d+.91)/.72, (t.z-.04)/2.92
    u = np.where(t.n[:, 0] > 0, u, 1-u)
    text = ndimage.map_coordinates(letters(), [(1-v)*1023, u*255], order=1, mode='constant')
    rim = 1-smooth(np.minimum(np.minimum(u, 1-u)*.72, np.minimum(v, 1-v)*2.92), .02, .03)
    red = np.maximum(text, rim)
    colour = mix(rgb('#c4b98f')*np.ones((len(t.s), 3)), rgb('#96302b'), red*(1-.35*smooth(t.at('blotch'), .6, .9)))
    colour = mix(colour, SOOT, .25*t.p('streak', t.d, t.z)*t.at('blotch')+.3*np.exp(-v/.03))
    tubes = .55+.45*np.cos((u-.5)*2*np.pi)**2
    dead = 1-.75*smooth(v, .70, .73)*(1-smooth(v, .84, .87))
    t.glow = colour*(tubes*dead*.9)[:, None]
    t.rough[:] = .35
    return colour


def ramp(t):
    """Grooves across the slope, red paint that stays in them, and yellow warning tiles at the top."""
    grain = t.at('grain', 2)
    groove = 1-smooth(abs(np.mod(t.d, .08)-.04), .004, .010)
    left = smooth(t.at('chip')+.3*groove, .55, .8)
    colour = mix(CONCRETE*(.85+.2*grain[:, None]), rgb('#7c3b34'), left*.75)
    knob = np.hypot(np.mod(t.d, .05)-.025, np.mod(t.s*.785, .05)-.025)
    strip = smooth(t.d, .9, .905)*(1-smooth(t.d, 1.2, 1.205))
    bump = 1-smooth(knob, .009, .013)
    colour = mix(colour, mix(CURB*(.8+.3*t.at('blotch')[:, None]), CONCRETE, smooth(t.at('chip', 2), .8, .9)*.8), strip)
    colour = mix(colour, SOOT, .3*groove*(1-strip)+.35*np.exp(-t.d/.08))
    t.height += -.003*groove*(1-strip)+.004*bump*strip+.0005*(grain-.5)
    return mix(colour, DUST, .25*t.at('cloud'))


KINDS.update(ramp=ramp, asphalt=asphalt, raw=raw, screed=screed, brick=brick, pavers=pavers, energy=energy, glazed=glazed, steel=steel,
             post=painted_steel('#2f6f72'), truss=painted_steel('#3b6b4b'), box=painted_steel('#5f5d57'), rebar=rebar, zinc=zinc, clear=clear,
             plastic=plastic, pvc=pvc, rubber=rubber, rope=rope, wood=wood, door=door, tarp=tarp, cloth=cloth,
             orange=produce('#b8641f', '#c98a2e'), green=produce('#5d7a33', '#8a8f3c'), sign=sign)


def train(t):
    """A metro car: white over red, with a band of windows that are lit at night."""
    t.rough[:] = .35+.2*t.at('blotch')
    side = abs(t.n[:, 1]) > .7
    colour = mix(rgb('#b9b8b0')*np.ones((len(t.s), 3)), rgb('#9a2b28'), smooth(t.z, 1.02, 1.0)+smooth(t.z, 2.72, 2.74)*(1-smooth(t.z, 2.9, 2.92)))
    bay = np.mod(t.s+6, 2.0)
    window = side*smooth(t.z, 1.28, 1.3)*(1-smooth(t.z, 2.38, 2.4))*smooth(bay, .14, .16)*(1-smooth(bay, 1.84, 1.86))
    door = side*(np.mod(t.s+6, 4.0) < 2)*(1-smooth(abs(np.mod(t.s+6, 4.0)-1), .006, .014))*smooth(t.z, .35, .36)*(1-smooth(t.z, 2.5, 2.52))
    front = (abs(t.n[:, 0]) > .6)*smooth(t.z, 1.3, 1.32)*(1-smooth(t.z, 2.5, 2.52))*(abs(t.d) < 1.1)
    window = np.maximum(window, front)
    colour = mix(colour, rgb('#1d2628'), window)
    colour = mix(colour, SOOT, np.maximum(door*.8, .35*np.exp(-np.maximum(t.z-.3, 0)/.25)))
    t.glow = rgb('#d9d2b4')*(.5*window*(1-front))[:, None]
    return mix(colour, DUST, .2*t.up+.12*t.at('streak'))


def leaf(t):
    """The dense crown of a pruned ficus. A few veins glow, as on the promenades of Las Flores."""
    # Seen from the side a crown is a tangle of small leaves, so the pattern follows the way each spot looks.
    around = np.arctan2(t.n[:, 1], t.n[:, 0])*3/(2*np.pi)
    each, grain = t.p('chip', around, t.z*.7, 3), t.p('grain', around, t.z, 3)
    light = smooth(t.n[:, 2], -.6, 1)
    colour = mix(rgb('#22331f')*np.ones((len(t.s), 3)), rgb('#5b7a3c'), np.clip(.15+.55*light*each+.3*grain, 0, 1))
    colour = mix(colour, rgb('#10170e'), smooth(.42-each, 0, .2)*.8)
    vein = 1-smooth(abs(t.p('crack', around, t.z*.7, 1)-.5), .002, .012)
    t.glow = rgb('#5fd0a8')*(.35*vein)[:, None]
    t.height += .018*(each-.5)+.004*(grain-.5)
    return mix(colour, DUST, .12*light)


def bark(t):
    t.height += .008*(t.at('streak')-.5)
    return rgb('#7d766a')*(.65+.5*t.at('streak')[:, None])


def solar(t):
    """Cells of 12 cm behind glass."""
    line = np.minimum(abs(np.mod(t.a+.06, .12)-.06), abs(np.mod(t.b+.06, .12)-.06))
    t.rough[:] = .2
    return mix(mix(rgb('#1b2740')*np.ones((len(t.s), 3)), rgb('#8b9097'), 1-smooth(line, .0015, .004)), DUST, .2+.3*t.at('blotch'))


def lamp(t):
    t.rough[:] = .4
    t.glow = rgb('#ffcf8a')*np.ones((len(t.s), 3))
    return rgb('#c9c2ae')*np.ones((len(t.s), 3))


def tail(t):
    t.glow = rgb('#a3201c')*.7*np.ones((len(t.s), 3))
    return rgb('#7c1f1c')*np.ones((len(t.s), 3))


def tyre(t):
    return mix(rgb('#1c1c1c')*np.ones((len(t.s), 3)), DUST, .2+.25*t.at('blotch'))


KINDS.update(train=train, leaf=leaf, bark=bark, solar=solar, lamp=lamp, tail=tail, tyre=tyre, car=painted_steel('#a9a79d'), moto=painted_steel('#9c2f2a'))


def terrazzo(t):
    """A platform floor, with the white edge and the yellow studs that warn of the track."""
    grain, side = t.at('grain', 3), abs(t.d)
    chip = smooth(t.at('chip', 3), .72, .8)
    colour = mix(rgb('#8f8b82')*(.9+.15*t.at('blotch')[:, None]), rgb('#c4beb0'), chip*.5)
    tile = np.minimum(abs(np.mod(t.a+.3, .6)-.3), abs(np.mod(t.b+.3, .6)-.3))
    joint = 1-smooth(tile, .002, .005)
    on = t.up*(t.z > 9.3)
    studs = on*smooth(side, 1.795, 1.8)*(1-smooth(side, 2.2, 2.205))
    knob = np.hypot(np.mod(t.a, .05)-.025, np.mod(t.b, .05)-.025)
    colour = mix(colour, mix(CURB*(.85+.3*t.at('blotch')[:, None]), CONCRETE, smooth(t.at('chip', 2), .84, .95)*.7), studs)
    colour = mix(colour, rgb('#bdb9ad'), on*(1-smooth(side, 1.6, 1.605))*(1-smooth(t.at('chip'), .7, .9)*.7))
    colour = mix(colour, SOOT, joint*.5*(1-studs)+.25*(1-smooth(t.at('spot'), .6, 1)))
    t.height += .004*(1-smooth(knob, .009, .013))*studs-.0012*joint+.0002*(grain-.5)
    t.rough[:] = .45+.25*t.at('blotch')
    return colour


def ribbed(t):
    """Roof sheet with folds every 25 cm."""
    colour = zinc(t)
    t.height += .02*smooth(np.cos(t.s*2*np.pi/.25), .6, .9)
    return colour


def tube(t):
    t.glow = rgb('#eef3ff')*np.ones((len(t.s), 3))
    return rgb('#cfd2d2')*np.ones((len(t.s), 3))


def written(text, wide, high, size):
    from PIL import Image, ImageDraw, ImageFont
    image = Image.new('L', (wide, high))
    draw, font = ImageDraw.Draw(image), ImageFont.load_default(size)
    # The letters of Pillow have no accents, so the one of an O is drawn here.
    plain = text.replace('Ó', 'O')
    left = (wide-draw.textlength(plain, font))/2
    draw.text((left, high/2), plain, 255, font, anchor='lm', stroke_width=2)
    if 'Ó' in text:
        before = text.index('Ó')
        x = left+(draw.textlength(plain[:before], font)+draw.textlength(plain[:before+1], font))/2
        top = high/2-size*.36
        draw.line((x-size*.03, top-size*.07, x+size*.10, top-size*.20), 255, round(size*.09))
    return np.asarray(image, float)/255


def name_board(name, worn=0):
    """The name of a station in white on the red of Linea 1, lit from inside. A worn one has stains and a dead end."""
    def make(t):
        u, v = (t.s+4.5)/9, (t.z-.03)/.94
        u = np.where(t.n[:, 1] < 0, u, 1-u)
        text = ndimage.map_coordinates(written(name, 2304, 240, 138), [(1-v)*239, u*2303], order=1, mode='constant')
        chip = worn*smooth(t.at('chip')+.15*(t.at('cloud', 1, .6)-.5), .88, .92)
        colour = mix(rgb('#8f2421')*(.9+.15*t.at('blotch')[:, None]), rgb('#e4e0d4'), np.maximum(text, smooth(abs(v-.5), .44, .45)))
        colour = mix(colour, rgb('#8b8a82'), chip)
        colour = mix(colour, RUST, worn*.5*smooth(t.p('streak', t.s, t.z), .7, .95)*smooth(v, .2, 1))
        front = abs(t.n[:, 1]) > .7
        t.glow = colour*(front*(1-chip)*(.55+.3*text)*(1-worn*.8*smooth(u, .80, .84)))[:, None]
        t.rough[:] = .35+.3*chip
        return t.grime(colour, .3, .5)
    return make


def roundel(t):
    """A white M on red: here is the metro."""
    u, v = t.s/.8+.5, (t.z-2.5)/.8
    u = np.where(t.n[:, 1] < 0, u, 1-u)
    text = ndimage.map_coordinates(written('M', 256, 256, 200), [(1-v)*255, u*255], order=1, mode='constant')
    colour = mix(rgb('#9a2622')*np.ones((len(t.s), 3)), rgb('#e9e5da'), text)
    t.glow = colour*((abs(t.n[:, 1]) > .7)*.8)[:, None]
    t.rough[:] = .35
    return colour


KINDS.update(terrazzo=terrazzo, ribbed=ribbed, tube=tube, name=name_board('ESTACIÓN MERCADO CENTRAL'), name_vieja=name_board('TERMINAL VIEJA LAS FLORES', 1), roundel=roundel, red=painted_steel('#8f2a27'))

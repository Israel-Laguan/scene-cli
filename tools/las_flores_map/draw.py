"""Draw map.png from map.json, height.png and ground.png. It knows nothing else, so the picture shows only what the data has.

    target/venv/bin/python tools/las_flores_map/draw.py [folder]
"""
import json
from math import cos, hypot, pi, sin
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter, map_coordinates

COLOURS = dict(ocean=(126, 178, 204), beach=(242, 226, 176), river=(104, 164, 200), swamp=(134, 166, 142), forest=(128, 163, 108), farmland=(196, 202, 130),
               scrub=(202, 200, 162), desert=(228, 216, 190), rock=(190, 174, 156), snow=(250, 251, 253), urban=(219, 205, 196), stones=(238, 233, 222), pasture=(222, 202, 132))
TOWN = dict(centre=(222, 198, 186), industry=(182, 180, 192), airport=(212, 210, 204))  # Town in some districts.
GROUND_ES = dict(ocean='Océano', beach='Playa', river='Agua dulce', swamp='Pantano', forest='Bosque', farmland='Cultivos', scrub='Matorral', desert='Desierto', rock='Roca', snow='Nieve', urban='Zona urbana', stones='Lecho de piedras', pasture='Pasto seco')
KINDS = dict(landmark=('Hito', (178, 34, 52)), neighbourhood=('Barrio', (120, 78, 60)), transport=('Transporte', (40, 60, 90)), nature=('Naturaleza', (38, 110, 60)), industry=('Industria', (105, 105, 112)),
             commerce=('Comercio', (214, 110, 20)), culture=('Cultura', (140, 50, 150)), government=('Gobierno', (25, 85, 160)), education=('Educación', (0, 130, 140)), leisure=('Ocio', (220, 60, 120)))
ROADS = dict(highway=((232, 150, 50), (150, 84, 20), 7), artery=((255, 222, 120), (150, 110, 40), 5.4), road=((255, 255, 255), (130, 120, 110), 4), mountain=((255, 255, 255), (130, 90, 60), 3.2), street=((255, 255, 255), (150, 138, 130), 1), track=((250, 240, 214), (140, 116, 80), 1.6))
ROADS_ES = dict(highway='Autopista', artery='Avenida', road='Calle o carretera', mountain='Camino de montaña', street='Calle', track='Camino rural')
INK, PAPER, WATER_INK = (44, 40, 38), (250, 247, 240), (28, 78, 120)
FONTS = {'plain': 'opentype/inter/Inter-Medium.otf', 'bold': 'opentype/inter/Inter-Bold.otf', 'title': 'truetype/dejavu/DejaVuSerif-Bold.ttf', 'water': 'truetype/liberation/LiberationSerif-Italic.ttf'}
CENTRE = ('city', 'central')  # Their places are numbered, and have names in the list.
EDGE, PANEL, SCALE = 56, 1500, 1/16  # SCALE is pixels per metre of the whole map.
ONLY_INSET = ('community_center_south', 'south_las_flores', 'san_miguel_dam', 'van_der_meer_southern_mine')  # They have their names in the inset of Vieja Las Flores.
# Names that need a place by hand, where many points are close together: pixels from the point to the middle of the name.
SHIFT = dict(minera_estrella_andes_mine=(-85, 66), sendero_del_puma=(-95, 132), resort_del_bosque=(66, 122), van_der_meer_group_northern_mine=(0, -108), andean_mountains=(96, -60), luz_del_rio_energy_plant=(104, 100),
             vinicola_la_hacienda=(26, 66), minera_estrella_valley_mine=(142, 16), rio_grande_dam=(150, -70), puerto_de_las_flores=(-150, 66), electric_vehicle_zone=(-132, -30), parador_el_descanso=(-60, -44), aeropuerto_internacional_de_las_flores=(-108, 6), camino_verde=(18, 34), paseo_de_las_estrellas=(-36, 54), 
             santa_rosa=(0, 40), old_las_flores=(270, -70))


def font(kind, size):
    return ImageFont.truetype(f'/usr/share/fonts/{FONTS[kind]}', size)


class View:
    """A window of the map on the sheet: corner in metres, pixels per metre, and place on the sheet."""
    def __init__(self, x, z, scale, size, at):
        self.x, self.z, self.scale, self.size, self.at = x, z, scale, size, at
        self.taken = []  # Boxes on the sheet that have text or a symbol.

    def __call__(self, points, more=1, sheet=False):
        p = (np.array(points, float).reshape(-1, np.array(points[0]).size if np.ndim(points) > 1 else len(points))[:, :2]-(self.x, self.z))*self.scale*more
        return [tuple(v) for v in (p+self.at if sheet else p)]

    def sees(self, x, z, edge=0):
        u, v = (x-self.x)*self.scale, (z-self.z)*self.scale
        return edge <= u <= self.size[0]-edge and edge <= v <= self.size[1]-edge


def relief(data, height, ground):
    """Colour of the ground, and the shade with light from the north-west, for the whole map."""
    frame, step = data['frame'], data['height']['step']
    colours = np.array([COLOURS[k] for k in COLOURS], 'f4')[ground]
    for d in data['districts']+[dict(s, polygons=[s['polygon']], holes=[]) for s in data['sectors']]:
        image = Image.new('1', ground.shape[::-1])
        pen = ImageDraw.Draw(image)
        for shapes, value in ((d['polygons'], 1), (d['holes'], 0)):
            for p in shapes:
                pen.polygon([((x-frame['x0'])/step, (z-frame['z0'])/step) for x, z in p], fill=value)
        tint = next((c for k, c in TOWN.items() if d['what'].startswith(k)), None)
        if tint:
            colours[np.array(image) & (ground == 10)] = tint
    sea = ground == 0
    for k in range(3):
        colours[..., k] = np.where(sea, colours[..., k], gaussian_filter(colours[..., k], .8))
    deep = np.clip(-height/60, 0, 1)[..., None]**.6
    colours = np.where(sea[..., None], (1-deep)*np.array((176, 216, 226))+deep*np.array((88, 146, 186)), colours)
    shades = []
    for blur, strong in ((.6, 1.1), (2.5, 1.5)):
        gz, gx = np.gradient(gaussian_filter(height, blur), step)
        gx, gz = gx*strong*1.5, gz*strong*1.5
        light = np.array((-1, -1, 1.5))/np.linalg.norm((-1, -1, 1.5))
        shades.append((-gx*light[0]-gz*light[1]+light[2])/np.sqrt(gx*gx+gz*gz+1))
    shade = (.5*shades[0]+.5*shades[1])/light[2]
    shade = np.clip(1+(shade-1)*np.where(sea, 0, .55), .5, 1.25)
    return colours.astype('f4'), shade.astype('f4')


def land(data, colours, shade, farm, view):
    """The ground and the fields in one view."""
    frame, step = data['frame'], data['height']['step']
    cols = (view.x+(np.arange(view.size[0])+.5)/view.scale-frame['x0'])/step-.5
    rows = (view.z+(np.arange(view.size[1])+.5)/view.scale-frame['z0'])/step-.5
    at = np.meshgrid(rows, cols, indexing='ij')
    take = lambda a: map_coordinates(a, at, order=1, mode='nearest')
    colours = np.stack([take(colours[..., k]) for k in range(3)], -1)
    crops = np.array(crop_layer(data, view), 'f4')
    share = take(farm)  # Only where the ground is farmland.
    share = (np.clip((share-.5)*3+.5, 0, 1)*crops[..., 3]/255)[..., None]
    colours = colours*(1-share)+crops[..., :3]*share
    shade = take(shade)[..., None]
    lit = np.where(shade < 1, colours*shade+(1-shade)*np.array((66, 62, 84)), colours+(255-colours)*(shade-1)*1.5)
    return Image.fromarray(lit.clip(0, 255).astype('u1'))


def crop_layer(data, view):
    """The fields, each in the colour of its crop, a little lighter or darker than the next, with furrows where there is room."""
    q = 2
    image = Image.new('RGBA', (view.size[0]*q, view.size[1]*q), (*COLOURS['farmland'], 0))
    pen = ImageDraw.Draw(image)
    for n, f in enumerate(data['fields']):
        ring = view(f['polygon'], q)
        if not any(-200 < u < view.size[0]*q+200 and -200 < v < view.size[1]*q+200 for u, v in ring):
            continue
        colour = np.array(data['crops'][f['crop']]['colour'])*(1+.05*((n*7) % 5-2)/2)
        edge = tuple(int(c) for c in colour*.82)+(255,)
        pen.polygon(ring, fill=tuple(int(min(255, c)) for c in colour)+(255,))
        half = (len(ring)-1)//2
        top, bottom = np.array(ring[:half]), np.array(ring[half:2*half])[::-1]
        many = int(hypot(*(bottom[0]-top[0]))/(q*(9 if view.scale > .1 else 7)))
        for k in range(1, many):  # Rows along the valley.
            pen.line([tuple(p) for p in top+(bottom-top)*k/many], fill=tuple(int(c) for c in colour*.93)+(255,), width=q)
        pen.line(ring, fill=edge, width=q+1)
    return image.resize(view.size, Image.LANCZOS)


def dashes(pen, points, colour, width, on, off):
    p = np.array(points, float)
    s = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
    for a in np.arange(0, s[-1], on+off):
        t = np.array([a, *s[(s > a) & (s < a+on)], min(a+on, s[-1])])
        pen.line(list(zip(np.interp(t, s, p[:, 0]), np.interp(t, s, p[:, 1]))), fill=colour, width=round(width))


def animal(pen, u, v, s, kind):
    """A small cow, sheep or llama that looks to the east."""
    dark = dict(vacas=(92, 54, 34, 255), ovejas=(250, 248, 240, 255), llamas=(150, 104, 62, 255))[kind]
    line = (92, 74, 56, 255)
    for a in (-2.2, -1.1, 1.1, 2.2):  # Legs.
        pen.line([(u+a*s, v), (u+a*s, v+3*s)], fill=line if kind == 'ovejas' else dark, width=round(.9*s))
    pen.ellipse([u-3.2*s, v-1.8*s, u+3*s, v+1.6*s], fill=dark, outline=line)
    neck = 3.6 if kind == 'llamas' else 1.2
    pen.line([(u+2.4*s, v), (u+3.3*s, v-neck*s)], fill=dark, width=round(1.3*s))
    pen.ellipse([u+2.4*s, v-(neck+1)*s, u+5*s, v-(neck-1)*s], fill=line if kind == 'ovejas' else dark)


def features(data, view, thick):
    """All lines and areas, drawn at twice the size and then made small."""
    q = 2
    image = Image.new('RGBA', (view.size[0]*q, view.size[1]*q), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    w = q*thick
    to = lambda p: view(p, q)
    for c in data['canals']:
        pen.line(to(c['points']), fill=(84, 146, 190, 255), width=round((2.6 if c['width'] > 5 else 1.5)*w))
    for t in data['tree_rows']:
        dashes(pen, to(t['points']), (70, 108, 58, 255) if t['kind'] != 'molles' else (92, 128, 50, 255), 2.6*w, 2.6*w, 3*w)
    for p in data['fences']:  # A thin line with posts.
        line = to(p['points'])
        pen.line(line, fill=(134, 100, 58, 255), width=round(1.1*w))
        dashes(pen, line, (134, 100, 58, 255), 3.4*w, 1.3*w, 8*w)
    for c in data['corrals']:
        u, v = to([(c['x'], c['z'])])[0]
        r = [max(3.2*w, m*view.scale*q/2) for m in c['size']]
        pen.rectangle([u-r[0], v-r[1], u+r[0], v+r[1]], outline=(110, 76, 40, 255), width=round(1.5*w))
    for c in data['water_tanks']:
        u, v = to([(c['x'], c['z'])])[0]
        pen.ellipse([u-3*w, v-3*w, u+3*w, v+3*w], fill=(104, 164, 200, 255), outline=(70, 90, 110, 255), width=round(w))
    for h in data['herds']:
        animal(pen, *to([(h['x'], h['z'])])[0], 2.1*w, h['animals'])
    for h in data['houses']:
        u, v = to([(h['x'], h['z'])])[0]
        r = [max(1.5*w, m*view.scale*q/2) for m in h['size']]
        pen.rectangle([u-r[0], v-r[1], u+r[0], v+r[1]], fill=(128, 84, 72, 255))
    for s in data['streets']:
        pen.line(to(s['points']), fill=(255, 253, 250, 215), width=round(1.3*w))
    for d in data['districts']:
        for ring in d['polygons']+d['holes']:
            pen.line(to(ring), fill=(255, 255, 255, 210), width=round(6*w), joint='curve')
            pen.line(to(ring), fill=(120, 60, 110, 190), width=round(1.8*w), joint='curve')
    for d in data['sectors']:
        if d['what'] == 'pastures':  # Its fences show it.
            continue
        dashes(pen, to(d['polygon']), (120, 60, 110, 170), 1.8*w, 14*w, 9*w)
    for r in data['rivers']:
        p = np.array(r['points'])
        for a, b in zip(p[:-1:2], p[2::2]):
            pen.line(to([a, b]), fill=(*COLOURS['river'], 255), width=round(max((5.5 if b[3] > 50 else 3)*w, b[3]*view.scale*q)))
    for lake in data['lakes']:
        pen.polygon(to(lake['polygon']), fill=(*COLOURS['river'], 255), outline=(60, 120, 165, 255), width=round(1.5*w))
        pen.line(to(lake['wall']['points']), fill=(60, 56, 60, 255), width=round(6*w))
    pen.line(to(data['coast']), fill=(60, 110, 150, 255), width=round(1.6*w), joint='curve')
    for d in data['islands']:
        pen.line(to(d['polygon']), fill=(60, 110, 150, 255), width=round(1.6*w), joint='curve')
    for t in data['trails']:
        dashes(pen, to(t['points']), (120, 60, 30, 255), 2.4*w, 5*w, 5*w)
    for f in data['ferries']:
        dashes(pen, to(f['points']), (*WATER_INK, 255), 2*w, 10*w, 8*w)
    order = sorted(data['roads'], key=lambda r: -list(ROADS).index(r['kind']))
    for layer in (1, 0):
        for r in order:
            pen.line(to(r['points']), fill=(*ROADS[r['kind']][layer], 255), width=round((ROADS[r['kind']][2]+(2.2 if layer else 0))*w*.9), joint='curve')
    for b in data['bridges']:
        u, v = to([(b['x'], b['z'])])[0]
        pen.rectangle([u-4.5*w, v-4.5*w, u+4.5*w, v+4.5*w], fill=(255, 255, 255, 255), outline=(*INK, 255), width=round(1.6*w))
    for r in data['rail']:
        pen.line(to(r['points']), fill=(60, 56, 60, 255), width=round(3*w), joint='curve')
        dashes(pen, to(r['points']), (255, 255, 255, 255), 1.5*w, 7*w, 7*w)
    for side, m in zip((-1, 1, 0), data['metro']):
        p = np.array(to(m['points']))
        way = np.gradient(p, axis=0)
        way /= np.hypot(*way.T)[:, None]+1e-9
        p = p+np.stack([-way[:, 1], way[:, 0]], 1)*side*2.6*w  # Lines that share a street lie next to each other.
        pen.line([tuple(v) for v in p], fill=(255, 255, 255, 220), width=round(5.6*w), joint='curve')
        pen.line([tuple(v) for v in p], fill=m['colour'], width=round(3.4*w), joint='curve')
        if 'viaduct' in m:  # Its piers are ticks across the line.
            ends = [np.hypot(*(np.array(m['points'])[:, :2]-m['viaduct'][e]).T).argmin() for e in ('start', 'end')]
            part = p[ends[0]:ends[1]+1]
            pen.line([tuple(v) for v in part], fill=m['colour'], width=round(4.6*w), joint='curve')
            s = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(part, axis=0).T))])
            for t in np.arange(0, s[-1], 11*w):
                c = np.array([np.interp(t, s, part[:, k]) for k in (0, 1)])
                k = min(np.searchsorted(s, t), len(part)-2)
                n = np.array([part[k][1]-part[k+1][1], part[k+1][0]-part[k][0]])
                n = n/hypot(*n)*5*w
                pen.line([tuple(c-n), tuple(c+n)], fill=m['colour'], width=round(1.6*w))
    for m in data['metro']+data['rail']:
        for s in m['stations']:
            u, v = to([(s['x'], s['z'])])[0]
            r = 4.6*w
            pen.ellipse([u-r, v-r, u+r, v+r], fill='white', outline=m.get('colour', INK), width=round(2*w))
    for p in data['port']['piers']:
        a, b = np.array(p['a'], float), np.array(p['b'], float)
        side = np.array([b[1]-a[1], a[0]-b[0]])/hypot(*(b-a))*p['width']/2
        pen.polygon(to([a+side, b+side, b-side, a-side]), fill=(150, 146, 146, 255), outline=(*INK, 255), width=round(1.2*w))
    a, b = data['runway']['a'], data['runway']['b']
    pen.line(to([a, b]), fill=(70, 70, 78, 255), width=round(10*w))
    dashes(pen, to([a, b]), (255, 255, 255, 255), 1.6*w, 9*w, 8*w)
    return image.resize(view.size, Image.LANCZOS)


class Names:
    """Writes names so that none covers another."""
    def __init__(self, pen):
        self.pen, self.failed = pen, []

    def free(self, view, box):
        x0, y0 = view.at
        inside = box[0] >= x0+5 and box[1] >= y0+5 and box[2] <= x0+view.size[0]-5 and box[3] <= y0+view.size[1]-5
        return inside and all(box[2] < b[0] or box[0] > b[2] or box[3] < b[1] or box[1] > b[3] for b in view.taken)

    def put(self, view, text, u, v, face, colour=INK, halo=PAPER, gap=9, wide=3, middle=False, reach=1, align='center', shift=None, leader=False):
        """Try places around the point (u, v) of the sheet, the best ones first."""
        box = self.pen.multiline_textbbox((0, 0), text, font=face, spacing=2, align=align)
        w, h = box[2]-box[0], box[3]-box[1]
        tries = [(-w/2, -h/2)] if middle else []
        if shift:
            tries.append((shift[0]-w/2, shift[1]-h/2))
        for far in range(1, 2+reach*3):
            g = gap*far
            tries += [(g, -h/2), (-g-w, -h/2), (-w/2, -g-h), (-w/2, g), (g*.8, -g*.8-h), (g*.8, g*.8), (-g*.8-w, -g*.8-h), (-g*.8-w, g*.8)]
        if middle:
            tries += [(-w/2+a, -h/2+b) for r in range(20, 200, 20) for a, b in ((0, -r), (0, r), (r, 0), (-r, 0))]
        for i, (dx, dy) in enumerate(tries):
            new = (u+dx-wide, v+dy-wide, u+dx+w+wide, v+dy+h+wide)
            if self.free(view, new):
                view.taken.append(new)
                if leader and (i >= 8 or shift):  # Far from its point, so a thin line leads there.
                    end = (min(max(u, new[0]), new[2]), min(max(v, new[1]), new[3]))
                    far = hypot(end[0]-u, end[1]-v)
                    start = u+(end[0]-u)*9/far, v+(end[1]-v)*9/far
                    self.pen.line([start, end], fill=PAPER, width=5)
                    self.pen.line([start, end], fill=colour, width=2)
                self.pen.multiline_text((u+dx-box[0], v+dy-box[1]), text, font=face, fill=colour, spacing=2, align=align, stroke_width=wide, stroke_fill=halo)
                return
        self.failed.append(text)


def spaced(text):
    return '\u2009'.join(text.upper())


def turned(image, text, centre, angle, face, colour):
    """Text at an angle, for water and streets."""
    box = face.getbbox(text, stroke_width=3)
    tile = Image.new('RGBA', (box[2]-box[0]+8, box[3]-box[1]+8), (0, 0, 0, 0))
    ImageDraw.Draw(tile).text((4-box[0], 4-box[1]), text, font=face, fill=(*colour, 255), stroke_width=3, stroke_fill=(*PAPER, 200))
    tile = tile.rotate(angle, Image.BICUBIC, expand=True)
    at = round(centre[0]-tile.width/2), round(centre[1]-tile.height/2)
    image.paste(tile, at, tile)
    a, long, high = np.radians(angle), box[2]-box[0], box[3]-box[1]
    along = np.arange(-long/2+high/2, long/2, high*.8)  # Small boxes along the text, so that other names can stand close to it.
    return [(centre[0]+t*cos(a)-high*.55, centre[1]-t*sin(a)-high*.55, centre[0]+t*cos(a)+high*.55, centre[1]-t*sin(a)+high*.55) for t in along]


def symbol(pen, view, place, number=None):
    u, v = view([(place['x'], place['z'])], sheet=True)[0]
    r = 15 if number else 7
    pen.ellipse([u-r, v-r, u+r, v+r], fill=KINDS[place['kind']][1], outline='white', width=2)
    if number:
        pen.text((u, v), str(number), font=font('bold', 17), fill='white', anchor='mm')
    return u, v


def scenes(pen, view, data, size):
    for k, s in enumerate(data['scenes']):
        (a, b), (c, d) = view([s['origin'], np.add(s['origin'], s['size'])], sheet=True)
        if not (view.sees(*s['origin']) and view.sees(*np.add(s['origin'], s['size']))):
            continue
        pen.rectangle([a, b, c, d], outline=(200, 0, 110), width=3)
        tag = (a-size, b-size, a, b) if a-size > view.at[0] else (a, b, a+size, b+size)
        pen.rectangle(tag, fill=(200, 0, 110))
        pen.text(((tag[0]+tag[2])/2, (tag[1]+tag[3])/2), chr(65+k), font=font('bold', round(size*.8)), fill='white', anchor='mm')
        view.taken.append(tag)


def main(folder):
    data = json.loads((folder/'map.json').read_text())
    frame = data['frame']
    height = np.array(Image.open(folder/'height.png')).astype('f4')*data['height']['unit']+data['height']['lowest']
    ground = np.array(Image.open(folder/'ground.png'))
    wide, tall = int((frame['x1']-frame['x0'])*SCALE), int((frame['z1']-frame['z0'])*SCALE)
    sheet = Image.new('RGB', (EDGE+wide+EDGE+PANEL+EDGE-10, EDGE+tall+EDGE), PAPER)
    whole = View(frame['x0'], frame['z0'], SCALE, (wide, tall), (EDGE, EDGE))
    left, top = EDGE+wide+EDGE, EDGE+146
    close = View(-16150, -14330, .168, (PANEL, 1480), (left, top))
    old = View(20350, -8700, .3, (PANEL, 880), (left, top+1480+310))
    ground_ = (*relief(data, height, ground), (ground == 5).astype('f4'))
    for view, thick in ((whole, 1), (close, 1.4), (old, 1.7)):
        part = land(data, *ground_, view)
        over = features(data, view, thick)
        part.paste(over, (0, 0), over)
        sheet.paste(part, view.at)
    pen = ImageDraw.Draw(sheet, 'RGBA')
    names = Names(pen)

    # The axes of the frame, every 4 km.
    u0 = whole([(0, 0)], sheet=True)[0]
    dashes(pen, [(u0[0], EDGE), (u0[0], EDGE+tall)], (200, 0, 110, 110), 2, 4, 14)
    small = font('plain', 24)
    for km in range(-32, 37, 4):
        u = whole([(km*1000, 0)], sheet=True)[0][0]
        for y, a in ((EDGE-8, 'ms'), (EDGE+tall+8, 'ma')):
            pen.text((u, y), 'x = 0' if km == 0 else f'{km:+d} km', font=small, fill=INK, anchor=a)
        pen.line([(u, EDGE), (u, EDGE+12)], fill=INK, width=3)
        pen.line([(u, EDGE+tall-12), (u, EDGE+tall)], fill=INK, width=3)
    for km in range(-32, 15, 4):
        v = whole([(0, km*1000)], sheet=True)[0][1]
        pen.line([(EDGE, v), (EDGE+12, v)], fill=INK, width=3)
        label = Image.new('RGB', (120, 30), PAPER)
        ImageDraw.Draw(label).text((60, 15), 'z = 0' if km == 0 else f'{km:+d} km', font=small, fill=INK, anchor='mm')
        sheet.paste(label.rotate(90, expand=True), (14, round(v)-60))

    scenes(pen, whole, data, 24)
    scenes(pen, close, data, 30)
    scenes(pen, old, data, 30)
    outside = [p for p in data['places'] if p['district'] not in CENTRE and p['id'] != 'rio_de_las_flores']  # The river has its name along it.
    inside = [p for p in data['places'] if p['district'] in CENTRE]
    town = [p for p in data['places'] if old.sees(p['x'], p['z'], 12)]
    for view, places in ((whole, outside), (old, town)):
        for p in places:
            u, v = symbol(pen, view, p)
            view.taken.append((u-7, v-7, u+7, v+7))
    for k, p in enumerate(inside, 1):
        u, v = symbol(pen, close, p, k)
        close.taken.append((u-15, v-15, u+15, v+15))
    for p in data['peaks']:
        u, v = whole([(p['x'], p['z'])], sheet=True)[0]
        pen.polygon([(u, v-9), (u-9, v+7), (u+9, v+7)], fill=(70, 56, 60), outline='white')
        whole.taken.append((u-9, v-9, u+9, v+9))
    for view in (whole, close, old):  # Keep names off the stations.
        for m in data['metro']+data['rail']:
            for s in m['stations']:
                u, v = view([(s['x'], s['z'])], sheet=True)[0]
                view.taken.append((u-6, v-6, u+6, v+6))

    def write_turned(view, text, x, z, angle, face, colour):
        box = turned(sheet, text, view([(x, z)], sheet=True)[0], angle, face, colour)
        view.taken += box

    # Water, from the data, and big regions.
    water = font('water', 40)
    mid = lambda points, k: points[int(len(points)*k)]
    write_turned(whole, 'O C É A N O   P A C Í F I C O', -18600, 3300, -21.8, font('water', 110), WATER_INK)
    river, east = (next(r['points'] for r in data['rivers'] if r['id'] == i) for i in ('rio_de_las_flores', 'brazo_este'))
    for line, k, text, off in ((river, .29, 'Río de las Flores', 400), (river, .84, 'Río de las Flores', 430), (east, .3, 'Brazo Este', 400)):
        a, b = mid(line, k-.03), mid(line, k+.03)
        angle = (np.degrees(np.arctan2(-(b[1]-a[1]), b[0]-a[0]))+90) % 180-90
        side = np.array((sin(np.radians(angle)), cos(np.radians(angle))))*off
        c = mid(line, k)
        write_turned(whole, text, c[0]+side[0], c[1]+side[1], angle, water, WATER_INK)
    for lake in data['lakes']:
        p = np.array(lake['polygon'])
        names.put(whole, lake['name'], *whole([(p[:, 0].max(), p[:, 1].mean())], sheet=True)[0], font('water', 34), WATER_INK, gap=8, wide=2)
    region = font('title', 66)
    for text, x, z, colour in (('C O R D I L L E R A   D E   L O S   A N D E S', -9000, -28500, (74, 62, 72)), ('B O S Q U E', -28000, -18800, (38, 84, 50)), ('D E S I E R T O', 30800, 3600, (134, 88, 34))):
        names.put(whole, text, *whole([(x, z)], sheet=True)[0], region, colour, wide=5, middle=True)
    write_turned(whole, 'L L A N O S   G A N A D E R O S', 8700, -7850, 16.5, font('title', 44), (122, 84, 30))
    write_turned(whole, 'T I E R R A   V A C Í A', -6300, -7650, -37, font('title', 38), (122, 100, 70))

    def centre_of(d):
        x, z = np.array(d['polygons'][0]).T
        return (x.min()+x.max())/2, (z.min()+z.max())/2
    at = dict(city=(-12300, -12000), north=(-17700, -11600), northeast=(-18700, -17000), industrial=(19500, -11900), southeast=(-3900, -7600), port=(-3900, -850), pacific=(-16300, -8100), south=(24300, -3250),
              los_andes=(16900, -29900), far_south=(31500, -11500))
    names.put(whole, 'Zona Industrial del Puerto', *whole([(-4300, 150)], sheet=True)[0], font('bold', 24), (92, 88, 120), middle=True)
    write_turned(whole, spaced('Distrito Central'), -14720, -9650, 90, font('bold', 20), (112, 44, 102))
    for d in data['districts']:
        where = at.get(d['id']) or centre_of(d)
        if d['id'] == 'central':  # Its name stands in the ring, on the west side.
            names.put(close, spaced('Distrito Central'), *close([(-12600, -13370)], sheet=True)[0], font('bold', 26), (112, 44, 102), wide=4, middle=True)
            continue
        names.put(whole, spaced(d['name_es'].split(' (')[0]), *whole([where], sheet=True)[0], font('bold', 27), (112, 44, 102), wide=4, middle=True)
        if d['id'] in CENTRE:
            names.put(close, spaced(d['name_es'].split(' (')[0]), *close([(-12300, -12000)], sheet=True)[0], font('bold', 26), (112, 44, 102), wide=4, middle=True)
    # Names of roads: at a straight piece, along the road.
    def street(view, road, x, z, text, size, off):
        line = np.array(next(r['points'] for r in data['roads'] if r['id'] == road))
        i = int(np.hypot(*(line[:, :2]-(x, z)).T).argmin())
        a, b = line[max(0, i-12)], line[min(len(line)-1, i+12)]
        angle = (np.degrees(np.arctan2(-(b[1]-a[1]), b[0]-a[0]))+90) % 180-90
        side = np.array((sin(np.radians(angle)), cos(np.radians(angle))))*off
        if not view.sees(*line[i][:2], 25):
            names.failed.append(text)
            return
        c = view([line[i]], sheet=True)[0]
        box = turned(sheet, text, (c[0]-side[0], c[1]-side[1]), angle, font('plain', size), (110, 66, 10))
        view.taken += box
    for road, x, z, text, off in (
            ('autopista_exterior', -26000, -17000, 'Autopista de Circunvalación Exterior', 24), ('autopista_exterior', 9000, -12500, 'Autopista de Circunvalación Exterior', 24),
            ('carretera_de_los_andes', 21900, -21500, 'Carretera de los Andes', 26), ('carretera_del_rio', 21900, -11500, 'Carretera del Río', 24), ('carretera_del_norte', 1000, -9700, 'Carretera del Norte', -24),
            ('carretera_del_desierto', 27700, -6700, 'Carretera del Desierto', -24), ('avenida_independencia', -4900, -4700, 'Av. Independencia', 24), ('camino_de_los_molinos', 12300, -1550, 'Camino de los Molinos', -22),
            ('camino_de_las_estancias', 7000, -3900, 'Camino de las Estancias', 20)):
        street(whole, road, x, z, text, 24, off)
    for x, z in ((5600, -2200), (10780, -3650)):
        street(whole, 'carretera_del_valle', x, z, 'Carretera del Valle', 28, 27)
    for road, x, z, text in (
            ('avenida_de_las_naciones', -11300, -10900, 'Avenida de las Naciones'), ('avenida_independencia', -13650, -11300, 'Av. Independencia'),
            ('bulevar_progreso', -12800, -8500, 'Bulevar Progreso'), ('avenida_esperanza', -11700, -7560, 'Avenida Esperanza'), ('paseo_de_las_estrellas', -14300, -10000, 'Paseo de las Estrellas'),
            ('circunvalacion_las_flores', -12600, -12700, 'Circunvalación de Las Flores'), ('circunvalacion_las_flores', -9530, -9900, 'Circunvalación de Las Flores'),
            ('calle_del_sol', -10000, -10800, 'Calle del Sol'), ('calle_de_la_luna', -12680, -10700, 'Calle de la Luna'), ('calle_de_los_arboles', -10350, -8600, 'Calle de los Árboles'),
            ('avenida_independencia', -8250, -9050, 'Av. Independencia')):
        street(close, road, x, z, text, 21, 20)
    for road, x, z, text in (('carretera_del_valle', 21350, -7150, 'Carretera del Valle'), ('carretera_del_rio', 22300, -8060, 'Carretera del Río'), ('avenida_de_la_terminal', 21800, -6850, 'Avenida de la Terminal'),
                             ('carretera_del_desierto', 24100, -6250, 'Carretera del Desierto')):
        street(old, road, x, z, text, 23, 24)

    plain = font('plain', 27)
    for p in sorted(outside, key=lambda p: p['kind'] == 'transport'):
        text = p['name_es']
        if p['id'] in ONLY_INSET or p['id'] == 'agricultural_valley':  # The valley has its name in large letters.
            continue
        if len(text) > 20 and ' ' in text:  # Long names go on two lines.
            cut = min((i for i, c in enumerate(text) if c == ' '), key=lambda i: abs(i-len(text)/2))
            text = text[:cut]+'\n'+text[cut+1:]
        names.put(whole, text, *whole([(p['x'], p['z'])], sheet=True)[0], font('title', 40) if p['id'] == 'old_las_flores' else plain, INK, gap=12, reach=3, shift=SHIFT.get(p['id']), leader=p['id'] != 'las_tres_montanas')
    for p in town:
        names.put(old, p['name_es'], *old([(p['x'], p['z'])], sheet=True)[0], font('title', 34) if p['id'] == 'old_las_flores' else font('plain', 24), INK, gap=13, reach=3)
    for b in data['beaches']:
        if b['name'] == 'Playa de los Vientos':  # It is a place too.
            continue
        names.put(whole, b['name'], *whole([mid(b['line'], .5)], sheet=True)[0], font('water', 32), (130, 96, 30), gap=12, wide=2)
    for b in data['hills']:
        for view in (whole, old):
            if not view.sees(b['x'], b['z'], 20) or (view is whole) == (old.sees(b['x'], b['z'])):
                continue
            names.put(view, f"{b['name']}, {b['height']:.0f} m", *view([(b['x'], b['z'])], sheet=True)[0], font('water', 30), (96, 70, 40), gap=22, wide=2)
    high = max(data['peaks'], key=lambda p: p['height'])
    names.put(whole, f"{high['height']:.0f} m", *whole([(high['x'], high['z'])], sheet=True)[0], font('water', 32), (70, 56, 60), gap=12, wide=2)

    said = set()
    for m in data['metro']+data['rail']:
        for s in m['stations']:
            if close.sees(s['x'], s['z'], 12) and s['name'] not in said:
                said.add(s['name'])
                names.put(close, s['name'].replace('Estación de Tren ', 'Tren '), *close([(s['x'], s['z'])], sheet=True)[0], font('bold', 18), (60, 60, 70), (255, 255, 255), gap=11, wide=2, reach=4)

    said = set()
    for m in data['metro']:
        for s in m['stations']:
            if s['name'] in said:
                continue
            said.add(s['name'])
            if old.sees(s['x'], s['z'], 12):
                names.put(old, 'Estación '+s['name'], *old([(s['x'], s['z'])], sheet=True)[0], font('bold', 20), (150, 24, 24), (255, 255, 255), gap=14, wide=2, reach=5, leader=True, shift=(-190, 76) if s['name'].startswith('Terminal') else None)
            elif whole.sees(s['x'], s['z']) and s['x'] > -8000 and not any(s['name'] in p['name_es'] for p in data['places']):
                names.put(whole, 'Est. '+s['name'], *whole([(s['x'], s['z'])], sheet=True)[0], font('bold', 21), (150, 24, 24), (255, 255, 255), gap=11, wide=2, reach=4, shift=(82, 8) if s['name'] == 'Fábricas I' else None)

    # The drive, as a line of text over the valley.
    drive, red = data['drives'][0], {s['name']: s['minutes'] for s in data['metro'][0]['stations']}
    rides = red['Terminal Vieja Las Flores']-red['Centro Financiero']
    text = f"Del centro a Vieja Las Flores: {drive['length']/1000:.0f} km\n{drive['minutes']:.0f} min por carretera, {rides:.0f} min en la Línea 1"
    names.put(whole, text, *whole([(8600, -10300)], sheet=True)[0], font('bold', 30), (110, 66, 10), wide=4, middle=True)

    # The seven parts of the drive, as a strip to read from left to right.
    u, v, size = EDGE+880, EDGE+tall-230, 2150
    pen.rectangle([u-40, v-110, u+size+40, v+156], fill=(*PAPER, 235), outline=INK, width=2)
    pen.text((u, v-88), 'Lo que se ve en el camino, del centro a Vieja Las Flores', font=font('title', 36), fill=INK)
    tones = dict(ciudad=TOWN['centre'], tierra_vacia=COLOURS['desert'], puerto_y_aeropuerto=TOWN['airport'], llanos=COLOURS['pasture'], afueras=COLOURS['urban'], industria=TOWN['industry'], vieja_las_flores=(214, 160, 130))
    for k, part in enumerate(drive['parts'], 1):
        a, b = (u+part[e]*1000/drive['length']*size for e in ('from_km', 'to_km'))
        pen.rectangle([a, v-20, b, v+40], fill=tones[part['id']], outline=INK, width=2)
        pen.text(((a+b)/2, v+10), str(k), font=font('bold', 32), fill=INK, anchor='mm')
        if part['id'] == 'llanos':
            for n, kind in enumerate(('vacas', 'ovejas', 'llamas')):
                animal(pen, a+80+n*70, v+8, 4, kind)
        row = u+(k-1) % 4*size/4, v+78+(k-1)//4*46
        pen.text(row, f"{k}  {part['name_es']}, {part['to_km']-part['from_km']:.1f} km", font=font('plain', 27), fill=INK, anchor='lm')

    # Scale bar and north arrow.
    u, v = EDGE+80, EDGE+tall-80
    part = 2000*SCALE  # 2 km.
    for k in range(5):
        pen.rectangle([u+k*part, v, u+k*part+part, v+14], fill=INK if k % 2 == 0 else 'white', outline=INK, width=2)
    for k in range(6):
        pen.text((u+k*part, v-8), f'{2*k}', font=font('plain', 28), fill=INK, anchor='ms')
    pen.text((u+5*part+18, v+6), 'km', font=font('plain', 28), fill=INK, anchor='lm')
    u, v = EDGE+110, EDGE+tall-170
    pen.polygon([(u, v-70), (u-20, v), (u, v-16)], fill=INK)
    pen.polygon([(u, v-70), (u+20, v), (u, v-16)], fill='white', outline=INK)
    pen.text((u, v-78), 'N', font=font('bold', 34), fill=INK, anchor='ms')

    # The panel: title, inset, list and legend.
    pen.text((left, EDGE-12), 'Las Flores Ciudad Libre, 2077', font=font('title', 70), fill=INK)
    pen.text((left+4, EDGE+86), 'El centro. Los números están en la lista; en el mapa general, los demás lugares llevan su nombre.', font=font('plain', 25), fill=(96, 88, 84))
    pen.text((left+4, old.at[1]-46), 'Vieja Las Flores y su terminal', font=font('title', 32), fill=INK)
    for view in (whole, close, old):
        pen.rectangle([view.at[0]-2, view.at[1]-2, view.at[0]+view.size[0]+1, view.at[1]+view.size[1]+1], outline=INK, width=3)
    for view in (close, old):
        (a, b), (c, d) = whole([(view.x, view.z), (view.x+view.size[0]/view.scale, view.z+view.size[1]/view.scale)], sheet=True)
        pen.rectangle([a, b, c, d], outline=(44, 40, 38, 150), width=2)
    list_font, head = font('plain', 20), font('bold', 22)
    y = top+close.size[1]+24
    rows = -(-len(inside)//4)
    for k, p in enumerate(inside):
        u, v = left+14+(k//rows)*372, y+14+(k % rows)*33
        pen.ellipse([u-14, v-14, u+14, v+14], fill=KINDS[p['kind']][1])
        pen.text((u, v), str(k+1), font=font('bold', 16), fill='white', anchor='mm')
        pen.text((u+22, v), p['name_es'].replace('Centro Cultural Chino-Latino', 'C. Cultural Chino-Latino'), font=list_font, fill=INK, anchor='lm')
    y = old.at[1]+old.size[1]+16
    gap = 29
    columns = [left, left+215, left+425, left+790, left+1040]
    for u, text in zip(columns, ('Terreno', 'Lugares', 'Líneas', 'Cultivos', 'Escenas 3D')):
        pen.text((u, y), text, font=head, fill=INK)
    y += 42
    for k, name in enumerate(data['ground']['kinds']):
        pen.rectangle([columns[0], y+k*gap-10, columns[0]+34, y+k*gap+10], fill=COLOURS[name], outline=(120, 112, 106))
        pen.text((columns[0]+46, y+k*gap), GROUND_ES[name], font=list_font, fill=INK, anchor='lm')
    for k, (title, colour) in enumerate(KINDS.values()):
        pen.ellipse([columns[1], y+k*gap-9, columns[1]+18, y+k*gap+9], fill=colour)
        pen.text((columns[1]+30, y+k*gap), title, font=list_font, fill=INK, anchor='lm')
    rows = [(ROADS_ES[k], *ROADS[k][:2]) for k in ROADS]
    for k, (title, fill, edge) in enumerate(rows):
        pen.line([(columns[2], y+k*gap), (columns[2]+54, y+k*gap)], fill=edge, width=10)
        pen.line([(columns[2], y+k*gap), (columns[2]+54, y+k*gap)], fill=fill, width=6)
        pen.text((columns[2]+68, y+k*gap), title, font=list_font, fill=INK, anchor='lm')
    k = len(rows)
    for m in data['metro']:
        pen.line([(columns[2], y+k*gap), (columns[2]+54, y+k*gap)], fill=m['colour'], width=6)
        pen.ellipse([columns[2]+20, y+k*gap-7, columns[2]+34, y+k*gap+7], fill='white', outline=m['colour'], width=3)
        pen.text((columns[2]+68, y+k*gap), f"Metro, {m['name']}", font=list_font, fill=INK, anchor='lm')
        k += 1
    for j, c in enumerate(data['crops'].values()):
        pen.rectangle([columns[3], y+j*gap-10, columns[3]+34, y+j*gap+10], fill=tuple(c['colour']), outline=(120, 112, 106))
        pen.text((columns[3]+46, y+j*gap), c['name_es'], font=list_font, fill=INK, anchor='lm')
    for j, (title, colour) in enumerate((('Acequia', (84, 146, 190)), ('Caña o eucaliptos', (70, 108, 58)), ('Molles', (92, 128, 50))), len(data['crops'])):
        dashes(pen, [(columns[3], y+j*gap), (columns[3]+34, y+j*gap)], colour, 4, 40 if j == len(data['crops']) else 5, 5)
        pen.text((columns[3]+46, y+j*gap), title, font=list_font, fill=INK, anchor='lm')
    for title, colour, style in (('Tren', (60, 56, 60), 'rail'), ('Límite de distrito', (120, 60, 110), 'line'), ('Sendero', (120, 60, 30), 'dash'), ('Puente', INK, 'box')):
        line = [(columns[2], y+k*gap), (columns[2]+54, y+k*gap)]
        if style == 'box':
            pen.rectangle([columns[2]+18, y+k*gap-8, columns[2]+34, y+k*gap+8], fill='white', outline=INK, width=2)
        elif style == 'dash':
            dashes(pen, line, colour, 4, 7, 7)
        else:
            pen.line(line, fill=colour, width=6 if style == 'rail' else 3)
            if style == 'rail':
                dashes(pen, line, (255, 255, 255), 3, 8, 8)
        pen.text((columns[2]+68, y+k*gap), title, font=list_font, fill=INK, anchor='lm')
        k += 1
    j = len(data['crops'])+3
    pen.rectangle([columns[3], y+j*gap-10, columns[3]+34, y+j*gap+10], fill=COLOURS['pasture'], outline=(134, 100, 58), width=2)
    animal(pen, columns[3]+15, y+j*gap-1, 2, 'vacas')
    pen.text((columns[3]+46, y+j*gap), 'Potrero y ganado', font=list_font, fill=INK, anchor='lm')
    for k, s in enumerate(data['scenes']):
        pen.rectangle([columns[4], y+k*gap-11, columns[4]+22, y+k*gap+11], fill=(200, 0, 110))
        pen.text((columns[4]+11, y+k*gap), chr(65+k), font=font('bold', 17), fill='white', anchor='mm')
        pen.text((columns[4]+34, y+k*gap), f"{s['name']} ({s['size'][0]} × {s['size'][1]} m)", font=list_font, fill=INK, anchor='lm')
    if names.failed:
        print('No room for these names:', ', '.join(names.failed))
    sheet.point(lambda v: min(255, round(v/4)*4)).save(folder/'map.png', compress_level=8)  # Steps of 4, for a smaller file.


if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent)

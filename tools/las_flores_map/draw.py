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

COLOURS = dict(ocean=(126, 178, 204), beach=(242, 226, 176), river=(104, 164, 200), swamp=(134, 166, 142), forest=(128, 163, 108), farmland=(211, 212, 150),
               scrub=(208, 207, 168), desert=(234, 208, 160), rock=(184, 176, 166), snow=(250, 251, 253), urban=(224, 213, 205))
GROUND_ES = dict(ocean='Océano', beach='Playa', river='Agua dulce', swamp='Pantano', forest='Bosque', farmland='Cultivos', scrub='Matorral', desert='Desierto', rock='Roca', snow='Nieve', urban='Zona urbana')
KINDS = dict(landmark=('Hito', (178, 34, 52)), neighbourhood=('Barrio', (120, 78, 60)), transport=('Transporte', (40, 60, 90)), nature=('Naturaleza', (38, 110, 60)), industry=('Industria', (105, 105, 112)),
             commerce=('Comercio', (214, 110, 20)), culture=('Cultura', (140, 50, 150)), government=('Gobierno', (25, 85, 160)), education=('Educación', (0, 130, 140)), leisure=('Ocio', (220, 60, 120)))
ROADS = dict(highway=((232, 150, 50), (150, 84, 20), 7), artery=((255, 222, 120), (150, 110, 40), 5.4), road=((255, 255, 255), (130, 120, 110), 4), mountain=((255, 255, 255), (130, 90, 60), 3.2), street=((255, 255, 255), (150, 138, 130), 1))
ROADS_ES = dict(highway='Autopista', artery='Avenida', road='Calle o carretera', mountain='Camino de montaña', street='Calle del barrio viejo')
INK, PAPER, WATER_INK = (44, 40, 38), (250, 247, 240), (28, 78, 120)
FONTS = {'plain': 'opentype/inter/Inter-Medium.otf', 'bold': 'opentype/inter/Inter-Bold.otf', 'title': 'truetype/dejavu/DejaVuSerif-Bold.ttf', 'water': 'truetype/liberation/LiberationSerif-Italic.ttf'}
CENTRE = ('city', 'central')  # Their places are numbered, and have names in the list.
EDGE, PANEL = 56, 1480
# Names that need a place by hand, where many points are close together: pixels from the point to the middle of the name.
SHIFT = dict(van_der_meer_group_northern_mine=(-80, 100), resort_del_bosque=(40, 76), luz_del_rio_energy_plant=(105, 50), vinicola_la_hacienda=(195, 82), sendero_del_puma=(-175, 92), puerto_de_las_flores=(-148, 62),
             community_center_south=(-60, 62))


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


def land(height, ground, step, frame, view):
    """Colour of the ground with shade from the north-west."""
    colours = np.array([COLOURS[k] for k in COLOURS], 'f4')[ground]
    sea = ground == 0
    for k in range(3):
        colours[..., k] = np.where(sea, colours[..., k], gaussian_filter(colours[..., k], 1.1))
    deep = np.clip(-height/60, 0, 1)[..., None]**.55
    colours = np.where(sea[..., None], (1-deep)*np.array((176, 216, 226))+deep*np.array((84, 142, 182)), colours)
    shades = []
    for blur, strong in ((1, 1.1), (5, 1.5)):
        gz, gx = np.gradient(gaussian_filter(height, blur), step)
        gx, gz = gx*strong*1.5, gz*strong*1.5
        light = np.array((-1, -1, 1.5))/np.linalg.norm((-1, -1, 1.5))
        shades.append((-gx*light[0]-gz*light[1]+light[2])/np.sqrt(gx*gx+gz*gz+1))
    shade = (.5*shades[0]+.5*shades[1])/light[2]
    shade = np.clip(1+(shade-1)*np.where(sea, .12, .5), .56, 1.22)[..., None]
    lit = np.where(shade < 1, colours*shade+(1-shade)*np.array((66, 62, 84)), colours+(255-colours)*(shade-1)*1.5)
    cols = (view.x+(np.arange(view.size[0])+.5)/view.scale-frame['x0'])/step-.5
    rows = (view.z+(np.arange(view.size[1])+.5)/view.scale-frame['z0'])/step-.5
    at = np.meshgrid(rows, cols, indexing='ij')
    return Image.fromarray(np.stack([map_coordinates(lit[..., k], at, order=1, mode='nearest') for k in range(3)], -1).clip(0, 255).astype('u1'))


def dashes(pen, points, colour, width, on, off):
    p = np.array(points, float)
    s = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
    for a in np.arange(0, s[-1], on+off):
        t = np.array([a, *s[(s > a) & (s < a+on)], min(a+on, s[-1])])
        pen.line(list(zip(np.interp(t, s, p[:, 0]), np.interp(t, s, p[:, 1]))), fill=colour, width=round(width))


def features(data, view, thick):
    """All lines and areas, drawn at twice the size and then made small."""
    q = 2
    image = Image.new('RGBA', (view.size[0]*q, view.size[1]*q), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    w = q*thick
    to = lambda p: view(p, q)
    for d in data['districts']:
        for ring in d['polygons']+d['holes']:
            pen.line(to(ring), fill=(255, 255, 255, 210), width=round(6*w), joint='curve')
            pen.line(to(ring), fill=(120, 60, 110, 190), width=round(1.8*w), joint='curve')
    for d in data['sectors']:
        dashes(pen, to(d['polygon']), (120, 60, 110, 170), 1.8*w, 14*w, 9*w)
    for r in data['rivers']:
        p = np.array(r['points'])
        for a, b in zip(p[:-1:2], p[2::2]):
            pen.line(to([a, b]), fill=(*COLOURS['river'], 255), width=round(max(3*w, b[3]*view.scale*q)))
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
    for t in data['tunnels']:
        line = to(t['points'])
        pen.line(line, fill=(196, 180, 160, 255), width=round(7*w))
        dashes(pen, line, (110, 80, 40, 255), 7*w, 4*w, 6*w)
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
    return at[0], at[1], at[0]+tile.width, at[1]+tile.height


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
    frame, step = data['frame'], data['height']['step']
    height = np.array(Image.open(folder/'height.png')).astype('f4')*data['height']['unit']+data['height']['lowest']
    ground = np.array(Image.open(folder/'ground.png'))
    wide, tall = (frame['x1']-frame['x0'])//step, (frame['z1']-frame['z0'])//step
    sheet = Image.new('RGB', (EDGE+wide+EDGE+PANEL+EDGE-10, EDGE+tall+EDGE), PAPER)
    whole = View(frame['x0'], frame['z0'], 1/step, (wide, tall), (EDGE, EDGE))
    left, top = EDGE+wide+EDGE, EDGE+150
    close = View(-7480, -8870, .205, (PANEL, 1790), (left, top))
    for view, thick in ((whole, 1), (close, 1.5)):
        part = land(height, ground, step, frame, view)
        over = features(data, view, thick)
        part.paste(over, (0, 0), over)
        sheet.paste(part, view.at)
    pen = ImageDraw.Draw(sheet, 'RGBA')
    names = Names(pen)

    # The axes of the frame, every 2 km.
    u0 = whole([(0, 0)], sheet=True)[0]
    dashes(pen, [(u0[0], EDGE), (u0[0], EDGE+tall)], (200, 0, 110, 110), 2, 4, 14)
    small = font('plain', 19)
    for km in range(-10, 11, 2):
        u = whole([(km*1000, 0)], sheet=True)[0][0]
        for y, a in ((EDGE-8, 'ms'), (EDGE+tall+8, 'ma')):
            pen.text((u, y), 'x = 0' if km == 0 else f'{km:+d} km', font=small, fill=INK, anchor=a)
        pen.line([(u, EDGE), (u, EDGE+10)], fill=INK, width=2)
        pen.line([(u, EDGE+tall-10), (u, EDGE+tall)], fill=INK, width=2)
    for km in range(-20, 5, 2):
        v = whole([(0, km*1000)], sheet=True)[0][1]
        pen.line([(EDGE, v), (EDGE+10, v)], fill=INK, width=2)
        label = Image.new('RGB', (110, 24), PAPER)
        ImageDraw.Draw(label).text((55, 12), 'z = 0' if km == 0 else f'{km:+d} km', font=small, fill=INK, anchor='mm')
        label = label.rotate(90, expand=True)
        sheet.paste(label, (18, min(round(v)-55, EDGE+tall-110)))

    scenes(pen, whole, data, 22)
    scenes(pen, close, data, 30)
    outside = [p for p in data['places'] if p['district'] not in CENTRE and p['id'] != 'rio_de_las_flores']  # The river has its name along it.
    inside = [p for p in data['places'] if p['district'] in CENTRE]
    for p in outside:
        u, v = symbol(pen, whole, p)
        whole.taken.append((u-7, v-7, u+7, v+7))
    for k, p in enumerate(inside, 1):
        u, v = symbol(pen, close, p, k)
        close.taken.append((u-15, v-15, u+15, v+15))
    for p in data['peaks']:
        u, v = whole([(p['x'], p['z'])], sheet=True)[0]
        pen.polygon([(u, v-9), (u-9, v+7), (u+9, v+7)], fill=(70, 56, 60), outline='white')
        whole.taken.append((u-9, v-9, u+9, v+9))
    for view in (whole, close):  # Keep names off the stations.
        for m in data['metro']+data['rail']:
            for s in m['stations']:
                u, v = view([(s['x'], s['z'])], sheet=True)[0]
                view.taken.append((u-6, v-6, u+6, v+6))

    def write_turned(view, text, x, z, angle, face, colour):
        box = turned(sheet, text, view([(x, z)], sheet=True)[0], angle, face, colour)
        view.taken.append(box)

    # Water, from the data, and big regions.
    water = font('water', 32)
    mid = lambda points, k: points[int(len(points)*k)]
    write_turned(whole, 'O C É A N O   P A C Í F I C O', -2800, 2700, 0, font('water', 60), WATER_INK)
    river, east = (next(r['points'] for r in data['rivers'] if r['id'] == i) for i in ('rio_de_las_flores', 'brazo_este'))
    for line, k, text, off in ((river, .41, 'Río de las Flores', 210), (east, .6, 'Brazo Este', 200)):
        a, b = mid(line, k-.03), mid(line, k+.03)
        angle = np.degrees(np.arctan2(-(b[1]-a[1]), b[0]-a[0]))
        angle = angle+180 if angle < -90 else angle
        way = np.array((b[0]-a[0], b[1]-a[1]))/hypot(b[0]-a[0], b[1]-a[1])
        c = mid(line, k)
        write_turned(whole, text, c[0]-way[1]*-off, c[1]+way[0]*-off, angle, water, WATER_INK)
    for lake in data['lakes']:
        p = np.array(lake['polygon'])
        names.put(whole, lake['name'], *whole([(p[:, 0].max(), p[:, 1].mean())], sheet=True)[0], font('water', 28), WATER_INK, gap=8, wide=2)
    region = font('title', 44)
    u, v = whole([(-5300, -19600)], sheet=True)[0]
    names.put(whole, 'C O R D I L L E R A   D E   L O S   A N D E S', u+450, v, region, (74, 62, 72), wide=4, middle=True)
    names.put(whole, 'B O S Q U E', *whole([(-10200, -13300)], sheet=True)[0], region, (38, 84, 50), wide=4, middle=True)
    names.put(whole, 'D E S I E R T O', *whole([(9500, -3300)], sheet=True)[0], region, (134, 88, 34), wide=4, middle=True)

    def centre_of(d):
        x, z = np.array(d['polygons'][0]).T
        return (x.min()+x.max())/2, (z.min()+z.max())/2
    at = dict(city=(-4700, -6900), central=(-4700, -8120), north=(-10230, -5350), northeast=(-5300, -11050), industrial=(1000, -8200), southeast=(200, -10900), port=(2900, -700), pacific=(-9300, -880), south=(4300, -6450),
              los_andes=(-2600, -17200), far_south=(10600, -10450))
    for d in data['districts']:
        where = at.get(d['id']) or centre_of(d)
        names.put(whole, spaced(d['name_es'].split(' (')[0]), *whole([where], sheet=True)[0], font('bold', 23), (112, 44, 102), wide=4, middle=True)
        if d['id'] in CENTRE:
            names.put(close, spaced(d['name_es'].split(' (')[0]), *close([dict(city=(-4700, -6900), central=(-4300, -8120))[d['id']]], sheet=True)[0], font('bold', 26), (112, 44, 102), wide=4, middle=True)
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
        view.taken.append(box)
    for road, x, z, text, off in (
            ('autopista_exterior', -8600, -11600, 'Autopista de Circunvalación Exterior', 20), ('autopista_exterior', 10500, -6000, 'Autopista Exterior', 20), ('carretera_de_los_andes', 2850, -14300, 'Carretera de los Andes', 30),
            ('camino_de_san_pedro', 9800, -8300, 'Camino de San Pedro', -20), ('corredor_logistico', 20, -6900, 'Corredor Logístico', 20), ('carretera_del_valle', 3600, -9300, 'Carretera del Valle', 20),
            ('avenida_de_la_terminal', 2450, -4240, 'Av. de la Terminal', 20), ('costanera', -1700, -390, 'Costanera', 20), ('camino_de_los_pantanos', -9650, -4000, 'Camino de los Pantanos', 20)):
        street(whole, road, x, z, text, 20, off)
    for road, x, z, text in (
            ('avenida_de_las_naciones', -3300, -5620, 'Avenida de las Naciones'), ('avenida_independencia', -2230, -4700, 'Avenida Independencia'), ('avenida_independencia', -5700, -6000, 'Av. Independencia'),
            ('bulevar_progreso', -4750, -3400, 'Bulevar Progreso'), ('bulevar_progreso', -2200, -5650, 'Bulevar Progreso'), ('avenida_esperanza', -3700, -2760, 'Avenida Esperanza'), ('paseo_de_las_estrellas', -3700, -3480, 'Paseo de las Estrellas'),
            ('circunvalacion_las_flores', -4500, -7560, 'Circunvalación de Las Flores'), ('circunvalacion_las_flores', -1540, -3500, 'Circunvalación de Las Flores'), ('costanera', -4200, -290, 'Costanera'),
            ('calle_del_sol', -2000, -6700, 'Calle del Sol'), ('calle_de_la_luna', -4680, -5500, 'Calle de la Luna'), ('calle_de_los_arboles', -2350, -4170, 'Calle de los Árboles'),
            ('avenida_del_puerto', -660, -1550, 'Avenida del Puerto')):
        street(close, road, x, z, text, 21, 20)

    plain = font('plain', 23)
    for p in sorted(outside, key=lambda p: p['kind'] == 'transport'):
        text = p['name_es']
        if len(text) > 18 and ' ' in text:  # Long names go on two lines.
            cut = min((i for i, c in enumerate(text) if c == ' '), key=lambda i: abs(i-len(text)/2))
            text = text[:cut]+'\n'+text[cut+1:]
        names.put(whole, text, *whole([(p['x'], p['z'])], sheet=True)[0], plain, INK, gap=12, reach=2, shift=SHIFT.get(p['id']), leader=p['id'] != 'las_tres_montanas')
    for name in ('Playa del Delta',):
        b = next(b for b in data['beaches'] if b['name'] == name)
        names.put(whole, name, *whole([mid(b['line'], .6)], sheet=True)[0], font('water', 27), (130, 96, 30), gap=12, wide=2)
    for b in data['hills']:
        if b['name'].startswith('Loma'):
            names.put(whole, f"{b['name']}, {b['height']:.0f} m", *whole([(b['x'], b['z'])], sheet=True)[0], font('water', 26), (96, 70, 40), gap=22, wide=2)
    high = max(data['peaks'], key=lambda p: p['height'])
    names.put(whole, f"{high['height']:.0f} m", *whole([(high['x'], high['z'])], sheet=True)[0], font('water', 26), (70, 56, 60), gap=12, wide=2)

    said = set()
    for m in data['metro']+data['rail']:
        for s in m['stations']:
            if close.sees(s['x'], s['z'], 12) and s['name'] not in said:
                said.add(s['name'])
                names.put(close, s['name'].replace('Estación de Tren ', 'Tren '), *close([(s['x'], s['z'])], sheet=True)[0], font('bold', 18), (60, 60, 70), (255, 255, 255), gap=11, wide=2, reach=4)

    # Scale bar and north arrow.
    u, v = EDGE+wide-640, EDGE+tall-70
    for k in range(5):
        pen.rectangle([u+k*100, v, u+k*100+100, v+12], fill=INK if k % 2 == 0 else 'white', outline=INK, width=2)
    for k in range(6):
        pen.text((u+k*100, v-8), f'{k}', font=font('plain', 22), fill=INK, anchor='ms')
    pen.text((u+516, v+6), 'km', font=font('plain', 22), fill=INK, anchor='lm')
    u, v = EDGE+wide-70, EDGE+tall-130
    pen.polygon([(u, v-70), (u-20, v), (u, v-16)], fill=INK)
    pen.polygon([(u, v-70), (u+20, v), (u, v-16)], fill='white', outline=INK)
    pen.text((u, v-78), 'N', font=font('bold', 34), fill=INK, anchor='ms')

    # The panel: title, inset, list and legend.
    pen.text((left, EDGE-12), 'Las Flores Ciudad Libre, 2077', font=font('title', 70), fill=INK)
    pen.text((left+4, EDGE+88), 'El centro a escala doble. Los números están en la lista; en el mapa general, los demás lugares llevan su nombre.', font=font('plain', 23), fill=(96, 88, 84))
    for view in (whole, close):
        pen.rectangle([view.at[0]-2, view.at[1]-2, view.at[0]+view.size[0]+1, view.at[1]+view.size[1]+1], outline=INK, width=3)
    (a, b), (c, d) = whole([(close.x, close.z), (close.x+close.size[0]/close.scale, close.z+close.size[1]/close.scale)], sheet=True)
    pen.rectangle([a, b, c, d], outline=(44, 40, 38, 130), width=2)
    list_font, head = font('plain', 20), font('bold', 22)
    y = top+close.size[1]+24
    rows = -(-len(inside)//4)
    for k, p in enumerate(inside):
        u, v = left+14+(k//rows)*372, y+14+(k % rows)*33
        pen.ellipse([u-14, v-14, u+14, v+14], fill=KINDS[p['kind']][1])
        pen.text((u, v), str(k+1), font=font('bold', 16), fill='white', anchor='mm')
        pen.text((u+22, v), p['name_es'].replace('Centro Cultural Chino-Latino', 'C. Cultural Chino-Latino'), font=list_font, fill=INK, anchor='lm')
    y += rows*33+22
    pen.line([(left, y-10), (left+PANEL, y-10)], fill=(170, 160, 150), width=2)
    gap = 31
    columns = [left, left+255, left+500, left+905]
    for u, text in zip(columns, ('Terreno', 'Lugares', 'Líneas', 'Escenas 3D')):
        pen.text((u, y), text, font=head, fill=INK)
    y += 44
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
    for k, s in enumerate(data['scenes']):
        pen.rectangle([columns[3], y+k*gap-11, columns[3]+22, y+k*gap+11], fill=(200, 0, 110))
        pen.text((columns[3]+11, y+k*gap), chr(65+k), font=font('bold', 17), fill='white', anchor='mm')
        pen.text((columns[3]+34, y+k*gap), f"{s['name']} ({s['size'][0]} x {s['size'][1]} m)", font=list_font, fill=INK, anchor='lm')
    if names.failed:
        print('No room for these names:', ', '.join(names.failed))
    sheet.save(folder/'map.png', optimize=True)


if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent)

"""The map of Las Flores as typed by hand: where everything is. build.py makes the terrain, the files and the picture of it.

Points are (x, z) in metres. x grows to the east and z to the south, so the north is a smaller z.
"""
FRAME = dict(x0=-12000, z0=-22000, x1=12000, z1=4000)
STEP = 10  # Metres for one pixel of height.png and ground.png.

# ---- The coast, from west to east. The land is north of it.
COAST = [(-12400, -350), (-11400, -150), (-10500, 60), (-9600, 0), (-8900, 40), (-8450, -120), (-8050, -520), (-7350, -740), (-6650, -600),
         (-6150, -180), (-5700, 20), (-4900, 60), (-3900, 110), (-2900, 130), (-1900, 90), (-1000, 30), (-400, 0), (0, 0), (500, 20),
         (900, 110), (1350, 300), (1800, 430), (2300, 380), (2750, 250), (3200, 60), (4100, -60), (5400, -120), (6700, -60), (8200, -260),
         (9800, -120), (11200, -330), (12400, -300)]
ISLAND = [(-10330, 2450), (-10000, 2050), (-9500, 1900), (-8950, 1780), (-8500, 2050), (-8350, 2500), (-8750, 2850), (-9350, 2800), (-9800, 3050), (-10200, 2900)]
BEACHES = [('Playa de la Bahía', -8300, -6300), ('Playa de los Vientos', -5900, -1000), ('Playa del Delta', 2900, 4300)]
CLIFFS = [(-11300, -8900, 28), (6300, 12400, 42)]  # From x, to x, metres high.

# ---- Height of the land by distance from the coast, before valleys, hills and texture.
PROFILE = [(0, 1.5), (300, 4), (1000, 7), (2000, 13), (3500, 19), (5000, 23), (7000, 27), (8500, 31), (10400, 40), (11500, 78), (12500, 165), (14000, 460),
           (15500, 900), (17000, 1420), (19000, 2080), (21000, 2480), (22500, 2640)]
HILLS = [  # name, x, z, radius in x, radius in z, metres high
    ('Cerro Dorado', -9350, 2330, 800, 480, 112),
    ('Loma del Sol', -6450, -10750, 900, 600, 70),
    ('Cerro San Miguel Norte', 5900, -5230, 380, 330, 45),
    ('Cerro San Miguel Sur', 6000, -4010, 420, 330, 45)]
# The scene that exists: corner, size and height of its level ground, and the hill of houses behind it.
OLD_SCENE = dict(x=3507, z=-5010, size=186, height=16)
OLD_HILL = ('Loma Vieja', 3600, -5192, 260, 157, 41)
PEAKS = [('Las Tres Montañas, oeste', -380, -17620, 560), ('Las Tres Montañas, centro', 80, -17800, 760), ('Las Tres Montañas, este', 540, -17620, 380)]

# ---- Water: (x, z, water level, width), from the source down to the sea.
RIVER = [(4300, -21990, 2560, 8), (4650, -20600, 2180, 10), (4150, -19400, 1740, 13), (3750, -18550, 1330, 16), (3560, -17750, 1196, 18), (3500, -16900, 1152, 20),
         (3760, -16300, 1000, 22), (4150, -15300, 740, 24), (4050, -14200, 455, 27), (4450, -13000, 200, 30), (4880, -11600, 82, 34), (4760, -10300, 41, 38),
         (4380, -9250, 31, 42), (4680, -8150, 25, 46), (4170, -7150, 21, 50), (4290, -6250, 17, 54), (4060, -5400, 13.5, 58), (3830, -4650, 10.5, 62),
         (3400, -3800, 7, 72), (2750, -2950, 4, 82), (2260, -2100, 2, 92), (1960, -1400, 1, 102), (1850, -850, .6, 110)]
EAST = [(9500, -21990, 2500, 6), (9750, -20200, 2050, 8), (9450, -18300, 1560, 10), (10050, -16300, 950, 12), (10300, -14500, 420, 14), (10000, -13000, 200, 16),
        (10130, -11600, 128, 18), (9500, -10000, 106, 20), (8900, -8400, 86, 22), (8000, -6700, 60, 24), (7200, -5300, 33, 26), (6450, -4700, 22, 27),
        (5750, -4600, 16.5, 28), (5000, -4480, 11.5, 30), (4300, -4180, 8.6, 32)]
DELTA = [[(1500, -450, .4, 62), (1150, -50, .2, 66), (950, 330, 0, 74)], [(1830, -300, .4, 70), (1700, 200, .2, 76), (1780, 620, 0, 86)],
         [(2250, -450, .4, 58), (2560, 0, .2, 62), (2780, 450, 0, 70)]]
LAKES = [dict(id='lago_rio_grande', name='Lago Río Grande', dam='rio_grande_dam', level=1226, wall=((3090, -16890), (3900, -16890))),
         dict(id='lago_san_miguel', name='Lago San Miguel', dam='san_miguel_dam', level=38, wall=((5760, -5030), (5760, -4180)))]

# ---- Districts. An arc is a border between two corners, and neighbours share it, so nothing overlaps.
ARCS = {
    'pacific_north_west': [(-10300, -1200), (-9200, -1150), (-8300, -1560), (-7300, -1820), (-6500, -1600)],
    'pacific_central': [(-6500, -1600), (-5900, -1080), (-4800, -960), (-3000, -920), (-1300, -930), (-650, -1000)],
    'central_west': [(-6500, -1600), (-7000, -2300), (-7050, -3900)],
    'central_north': [(-7050, -3900), (-7080, -5500), (-7050, -7200), (-6900, -8000)],
    'north_northeast': [(-6900, -8000), (-7300, -8450), (-7800, -8750)],
    'north_rest': [(-7800, -8750), (-9000, -8900), (-10600, -8700), (-11400, -7700), (-11450, -5600), (-10900, -4200), (-9500, -3800), (-8000, -3700), (-7050, -3900)],
    'central_northeast': [(-6900, -8000), (-6300, -8400), (-4500, -8450), (-2600, -8400)],
    'northeast_rest': [(-7800, -8750), (-8000, -9800), (-7600, -11000), (-6400, -11600), (-4600, -11700), (-3200, -11500), (-2600, -11000)],
    'northeast_southeast': [(-2600, -11000), (-2550, -9800), (-2600, -8400)],
    'central_southeast': [(-2600, -8400), (-1500, -8450), (-800, -8350)],
    'industrial_southeast': [(-800, -8350), (-300, -8750), (1000, -8850), (2500, -8850)],
    'southeast_rest': [(2500, -8850), (3050, -9400), (3100, -10800), (2600, -11600), (1000, -11850), (-1300, -11700), (-2600, -11000)],
    'central_industrial': [(-800, -8350), (-660, -7600), (-640, -5000), (-650, -2800)],
    'central_port': [(-650, -2800), (-640, -1900), (-650, -1000)],
    'industrial_port': [(-650, -2800), (900, -2850), (2500, -2900)],
    'industrial_south': [(2500, -2900), (2550, -5000), (2500, -8000)],
    'industrial_east': [(2500, -8000), (2550, -8400), (2500, -8850)],
    'port_south': [(2500, -2900), (3300, -2960), (4100, -2950)],
    'south_rest': [(4100, -2950), (5400, -2950), (6020, -3500), (6080, -5000), (6000, -7000), (5500, -7900), (4200, -8150), (2500, -8000)],
    'city': [(-3900, -1960), (-1900, -1930), (-1340, -2450), (-1300, -5000), (-1330, -7300), (-1800, -7740), (-3900, -7800), (-5800, -7780), (-6340, -7300), (-6400, -5000), (-6340, -2500),
             (-5900, -1990), (-3900, -1960)],
    'los_andes': [(3000, -16170), (1500, -16330), (200, -16750), (-1350, -16700), (-1500, -17200), (-600, -17420), (80, -17900), (800, -17430), (2400, -17100), (4200, -17010), (5500, -16970),
                  (5600, -16420), (4700, -16200), (3000, -16170)],
    'far_south': [(9500, -12300), (10900, -12500), (11700, -12100), (11800, -10900), (11000, -10250), (9900, -10350), (9350, -11000), (9500, -12300)],
    'coast_west': [(-10300, None), (-10300, -1200)], 'coast_middle': [(-650, None), (-650, -1000)], 'coast_east': [(4100, None), (4100, -2950)],
}
# A '-' walks the arc backwards. 'shore:a:b' is the coast from x = a to x = b.
DISTRICTS = [
    # id, name, name in Spanish, lore km2, what it is, height in the lore, arcs, arcs of a hole
    ('city', 'City District', 'Distrito Ciudad (El Centro)', 30, 'centre', (10, 30), ['city'], []),
    ('central', 'Central District (Suburbs)', 'Distrito Central', 15, 'houses', (5, 20),
     ['central_west', 'central_north', 'central_northeast', 'central_southeast', 'central_industrial', 'central_port', '-pacific_central'], ['city']),
    ('north', 'North District', 'Distrito Norte', 20, 'houses', (5, 15), ['central_north', 'north_northeast', 'north_rest'], []),
    ('northeast', 'Northeast District', 'Distrito Noreste', 15, 'houses', (10, 30), ['central_northeast', '-northeast_southeast', '-northeast_rest', '-north_northeast'], []),
    ('industrial', 'Industrial Zone District', 'Zona Industrial', 20, 'industry and houses', (20, 50),
     ['industrial_port', 'industrial_south', 'industrial_east', '-industrial_southeast', 'central_industrial'], []),
    ('southeast', 'Southeast District', 'Distrito Sureste', None, 'airport', (10, 30), ['central_southeast', 'industrial_southeast', 'southeast_rest', 'northeast_southeast'], []),
    ('port', 'Port District', 'Distrito Portuario', 15, 'port', (0, 5), ['shore:-650:4100', 'coast_east', '-port_south', '-industrial_port', 'central_port', '-coast_middle'], []),
    ('pacific', 'Pacific Coast District', 'Costa Pacífica', 10, 'beach towns', (0, 5), ['shore:-10300:-650', 'coast_middle', '-pacific_central', '-pacific_north_west', '-coast_west'], []),
    ('south', 'South District', 'Distrito Sur', 15, 'old town and farms', (10, 30), ['port_south', 'south_rest', '-industrial_south'], []),
    ('los_andes', 'Los Andes District', 'Los Andes', 5, 'mountain', (1500, 3000), ['los_andes'], []),
    ('far_south', 'Far South District', 'Extremo Sur', 5, 'desert', (100, 200), ['far_south'], []),
]
OLD_TOWN_NORTH = -5650  # Old Las Flores is the part of the South District south of this z. Its lore area is 10 km2.

# ---- Places: folder of the lore, x, z, kind, way the front looks, name in Spanish for the picture.
PLACES = {
    'city': [
        ('avenida_de_las_naciones', -3300, -6300, 'transport', 'south', 'Avenida de las Naciones'),
        ('avenida_independencia', -4300, -4700, 'transport', 'east', 'Avenida Independencia'),
        ('bolsa_de_valores_las_flores', -3120, -5090, 'commerce', 'west', 'Bolsa de Valores'),
        ('central_police_station', -4080, -5520, 'government', 'east', 'Central de Policía'),
        ('centro_cultural_chino_latino', -2130, -5380, 'culture', 'south', 'Centro Cultural Chino-Latino'),
        ('centro_empresarial', -2830, -4950, 'commerce', 'west', 'Centro Empresarial'),
        ('circunvalacion_las_flores', -6120, -4150, 'transport', 'south', 'Circunvalación'),
        ('city_council_palace', -3560, -5170, 'government', 'south', 'Palacio del Concejo'),
        ('financial_district', -2760, -5330, 'neighbourhood', 'west', 'Distrito Financiero'),
        ('la_casa_de_la_musica', -2700, -3580, 'culture', 'south', 'La Casa de la Música'),
        ('las_flores_free_city', -4650, -6250, 'landmark', 'south', 'Las Flores Ciudad Libre'),
        ('linea_1_roja', -3300, -7250, 'transport', 'south', 'Línea 1 Roja'),
        ('museo_de_arte_moderno', -2620, -3240, 'culture', 'north', 'Museo de Arte Moderno'),
        ('museo_de_historia_natural', -4250, -3740, 'culture', 'south', 'Museo de Historia Natural'),
        ('plaza_de_la_constitucion', -3560, -4960, 'landmark', 'south', 'Plaza de la Constitución'),
        ('teatro_nacional', -2500, -3580, 'culture', 'south', 'Teatro Nacional'),
        ('the_governor_offices', -3760, -5060, 'government', 'east', 'Oficinas del Gobernador'),
        ('world_trade_center', -3120, -4890, 'landmark', 'west', 'World Trade Center')],
    'central': [
        ('el_barrio_de_los_chinos', -980, -6560, 'neighbourhood', 'west', 'El Barrio de los Chinos'),
        ('embajada_de_china', -6760, -4960, 'government', 'south', 'Embajada de China'),
        ('mall_del_valle', -4050, -1450, 'commerce', 'south', 'Mall del Valle'),
        ('mercado_central', -2427, -1547, 'commerce', 'east', 'Mercado Central'),
        ('parque_de_las_montanas', -6080, -8080, 'nature', 'southeast', 'Parque de las Montañas'),
        ('red_district', -1060, -2150, 'neighbourhood', 'east', 'Distrito Rojo'),
        ('universidad_internacional_de_las_flores', -6720, -6150, 'education', 'east', 'Universidad Internacional'),
        ('universidad_nacional_de_las_flores', -980, -3900, 'education', 'west', 'Universidad Nacional'),
        ('zona_rosa', -6680, -7150, 'neighbourhood', 'east', 'Zona Rosa')],
    'north': [
        ('electric_vehicle_zone', -7750, -7950, 'industry', 'south', 'Zona de Vehículos Eléctricos'),
        ('mall_de_las_estrellas', -8450, -5830, 'commerce', 'south', 'Mall de las Estrellas'),
        ('north_las_flores', -9650, -6450, 'neighbourhood', 'east', 'Norte Las Flores'),
        ('paseo_de_las_estrellas', -7700, -5490, 'transport', 'east', 'Paseo de las Estrellas')],
    'northeast': [
        ('colegio_chino_latino', -4900, -9270, 'education', 'south', 'Colegio Chino-Latino'),
        ('meadowbrook_estates', -5700, -9560, 'neighbourhood', 'south', 'Meadowbrook Estates'),
        ('northeast', -4200, -10500, 'neighbourhood', 'south', 'Noreste (Zona Rica)'),
        ('universidad_del_valle', -3620, -9650, 'education', 'south', 'Universidad del Valle'),
        ('vista_del_sol', -6350, -10480, 'neighbourhood', 'south', 'Vista del Sol')],
    'industrial': [
        ('electra_battery_factory', 1350, -7300, 'industry', 'west', 'Fábrica de Baterías Electra'),
        ('linea_2_azul', 350, -4745, 'transport', 'east', 'Línea 2 Azul'),
        ('mercado_popular_las_flores', 1750, -4450, 'commerce', 'north', 'Mercado Popular'),
        ('neighborhoods_near_factories', 1500, -6050, 'neighbourhood', 'west', 'Barrios de las Fábricas'),
        ('zona_franca', 560, -3250, 'commerce', 'west', 'Zona Franca')],
    'southeast': [
        ('aeropuerto_internacional_de_las_flores', 0, -9900, 'transport', 'south', 'Aeropuerto Internacional'),
        ('camino_verde', -1500, -9150, 'neighbourhood', 'south', 'Camino Verde'),
        ('sierra_verde_park', 1700, -9250, 'nature', 'south', 'Parque Sierra Verde'),
        ('southeast', 900, -11250, 'neighbourhood', 'south', 'Sureste')],
    'port': [
        ('acuario_las_flores', 1020, -560, 'leisure', 'east', 'Acuario Las Flores'),
        ('centro_empresarial_chino_latino', -430, -1750, 'commerce', 'south', 'Centro Empresarial Chino-Latino'),
        ('linea_3_verde', -330, -2380, 'transport', 'south', 'Línea 3 Verde'),
        ('parque_de_atracciones_las_flores', 1500, -2000, 'leisure', 'west', 'Parque de Atracciones'),
        ('port_area', 620, -1330, 'neighbourhood', 'south', 'Zona Portuaria'),
        ('puerto_de_las_flores', 0, -130, 'transport', 'south', 'Puerto de Las Flores')],
    'pacific': [
        ('bahia_de_las_olas', -7050, -960, 'neighbourhood', 'south', 'Bahía de las Olas'),
        ('isla_de_oro', -9450, 2560, 'leisure', 'north', 'Isla de Oro'),
        ('pacific_coast', -5000, -480, 'neighbourhood', 'south', 'Costa Pacífica'),
        ('playa_de_los_vientos', -3600, -30, 'nature', 'south', 'Playa de los Vientos')],
    'south': [
        ('agricultural_valley', 3550, -7000, 'nature', 'east', 'Valle Agrícola'),
        ('community_center_south', 3330, -4350, 'culture', 'north', 'Centro Comunitario Sur'),
        ('old_las_flores', 4130, -4980, 'landmark', 'west', 'Vieja Las Flores'),
        ('san_miguel_dam', 5750, -4600, 'industry', 'west', 'Represa San Miguel'),
        ('south_las_flores', 3100, -5850, 'neighbourhood', 'east', 'Sur Las Flores'),
        ('van_der_meer_southern_mine', 5330, -3470, 'industry', 'west', 'Mina Sur Van der Meer')],
    'los_andes': [
        ('andean_mountains', 950, -17230, 'nature', 'south', 'Los Andes'),
        ('las_tres_montanas', 80, -17330, 'nature', 'south', 'Las Tres Montañas'),
        ('luz_del_rio_energy_plant', 3980, -16370, 'industry', 'south', 'Central Luz del Río'),
        ('minera_estrella_andes_mine', -1200, -16980, 'industry', 'south', 'Mina Andes, Minera Estrella'),
        ('minera_estrella_valley_mine', 5330, -16700, 'industry', 'south', 'Mina del Valle, Minera Estrella'),
        ('resort_del_bosque', 2380, -16560, 'leisure', 'south', 'Resort del Bosque'),
        ('rio_grande_dam', 3500, -16890, 'industry', 'south', 'Represa Río Grande'),
        ('sendero_del_puma', 620, -16900, 'nature', 'south', 'Sendero del Puma'),
        ('van_der_meer_group_northern_mine', 1530, -16700, 'industry', 'south', 'Mina Norte Van der Meer'),
        ('vinicola_la_hacienda', 4620, -16620, 'leisure', 'south', 'Vinícola La Hacienda')],
    'far_south': [
        ('far_south', 11150, -11000, 'nature', 'north', 'Extremo Sur'),
        ('san_pedro_de_los_pescadores', 10290, -11550, 'neighbourhood', 'west', 'San Pedro de los Pescadores')],
    None: [
        ('forest_and_swamps', -10050, -2750, 'nature', 'south', 'Bosque y Pantanos'),
        ('rio_de_las_flores', 4270, -9000, 'nature', 'south', 'Río de las Flores')],
}
ON_WATER = ('rio_grande_dam', 'san_miguel_dam', 'rio_de_las_flores')

# ---- Roads. The class sets the width and the steepest grade. 'route' finds its own way over the hills between the points.
CLASSES = {'highway': (28, .07), 'artery': (26, .09), 'road': (14, .11), 'mountain': (9, .14), 'street': (6, .09)}
RING = [(-3900, -2170), (-2400, -2150), (-1900, -2200), (-1570, -2600), (-1540, -3900), (-1530, -5200), (-1560, -7000), (-1950, -7530), (-3300, -7570), (-5500, -7560), (-6080, -7200), (-6130, -5900),
        (-6120, -4150), (-6080, -2700), (-5700, -2230), (-3900, -2170)]
ROADS = [
    ('avenida_de_las_naciones', 'Avenida de las Naciones', 'artery', False, [(-3300, -12300), (-3300, -11300), (-3300, -9400), (-3300, -7570), (-3300, -6300), (-3300, -4700), (-3130, -3950), (-2700, -3050),
                                                                            (-2420, -2450), (-2400, -2150), (-2400, -1400), (-2400, -900), (-2400, -330)]),
    ('avenida_independencia', 'Avenida Independencia', 'artery', False, [(-5900, -7850), (-5870, -6900), (-5600, -5700), (-5000, -4850), (-4300, -4700), (-3300, -4700), (-1530, -4700), (350, -4745), (2400, -4820),
                                                                         (3180, -4863), (3290, -4863), (3440, -4863), (3600, -4863), (3740, -4863), (3800, -4863), (4250, -4800)]),
    ('circunvalacion_las_flores', 'Circunvalación de Las Flores', 'artery', False, RING),
    ('bulevar_progreso', 'Bulevar Progreso', 'artery', False, [(-5730, -2240), (-4850, -3300), (-4000, -4200), (-3300, -4700), (-2300, -5600), (-1540, -6250), (-900, -6480)]),
    ('avenida_esperanza', 'Avenida Esperanza', 'artery', False, [(-5730, -2240), (-4600, -2650), (-3200, -2830), (-2050, -3150), (-1540, -3650), (-820, -4020)]),
    ('paseo_de_las_estrellas', 'Paseo de las Estrellas', 'artery', False, [(-2050, -3150), (-2400, -3400), (-2950, -3430), (-4200, -3560), (-5400, -4100), (-6120, -4650), (-7000, -5180), (-7700, -5490), (-8700, -6000),
                                                                          (-9350, -6700), (-9200, -7500)]),
    ('costanera', 'Costanera', 'artery', False, [(-10200, -560), (-9200, -560), (-8550, -820), (-8000, -1230), (-7200, -1330), (-6500, -1150), (-5950, -640), (-5000, -330), (-3900, -280), (-2400, -330), (-1000, -420),
                                                 (0, -620)]),
    ('avenida_del_puerto', 'Avenida del Puerto', 'artery', False, [(-1570, -2600), (-1000, -1960), (-500, -1350), (0, -620)]),
    ('corredor_logistico', 'Corredor Logístico', 'highway', False, [(0, -230), (0, -620), (60, -1800), (150, -3200), (60, -4740), (40, -6500), (0, -8200), (0, -9700)]),
    ('carretera_del_aeropuerto', 'Carretera del Aeropuerto', 'artery', False, [(-1560, -7000), (-1180, -7900), (-900, -8900), (-600, -9500), (0, -9700)]),
    ('carretera_del_valle', 'Carretera del Valle', 'road', False, [(3290, -4863), (3275, -5250), (3310, -5700), (3330, -7000), (3500, -8400), (3650, -9800), (3950, -11300), (3300, -12480)]),
    ('avenida_bilingue', 'Avenida Bilingüe', 'road', False, [(-3300, -9400), (-4200, -9230), (-5000, -9130), (-5700, -9400), (-6150, -10200), (-6500, -10380)]),
    ('camino_del_parque', 'Camino del Parque', 'road', False, [(-9200, -7500), (-8600, -7780), (-7750, -7820), (-6900, -7700), (-6080, -7900), (-5900, -7850), (-5870, -7480)]),
    ('calle_de_las_fabricas', 'Calle de las Fábricas', 'road', False, [(150, -3200), (900, -3300), (1700, -3800), (1750, -4795), (1400, -6000), (1230, -7300), (1500, -8600), (1500, -9350), (0, -9700)]),
    ('avenida_del_delta', 'Avenida del Delta', 'road', False, [(0, -620), (800, -700), (900, -1400), (1350, -2050), (900, -3300)]),
    ('calle_del_mercado', 'Calle del Mercado', 'road', False, [(-4050, -2170), (-4080, -1300), (-3900, -1200), (-2400, -1200)]),
    ('autopista_exterior', 'Autopista de Circunvalación Exterior', 'highway', True, [(-11990, -10300), (-8500, -11700), (-5900, -12060), (-3300, -12300), (0, -12480), (3300, -12480), (9000, -6700),
                                                                                   (11990, -5300)]),
    ('carretera_del_desierto', 'Carretera del Desierto', 'road', True, [(4250, -4800), (4850, -3900), (5330, -3600), (7600, -4000), (9000, -6700)]),
    ('camino_de_san_pedro', 'Camino de San Pedro', 'road', True, [(9000, -6700), (10000, -8800), (10420, -11450), (11150, -11150)]),
    ('carretera_de_los_andes', 'Carretera de los Andes', 'mountain', True, [(3300, -12480), (3000, -14300), (3160, -16740)]),
    ('camino_de_las_minas', 'Camino de las Minas', 'mountain', True, [(3160, -16740), (2400, -16500), (1530, -16620), (80, -17080), (-1150, -16900)]),
    ('camino_de_la_vina', 'Camino de la Viña', 'mountain', True, [(3160, -16740), (4050, -16330), (4620, -16540), (5300, -16600)]),
    ('camino_de_los_pantanos', 'Camino de los Pantanos', 'road', False, [(-9200, -560), (-9650, -1700), (-9880, -2750), (-9500, -4100), (-9000, -5200), (-8700, -6000)]),
    ('calle_del_sol', 'Calle del Sol', 'road', False, [(-2000, -4700), (-2000, -5850), (-2000, -7530)]),
    ('calle_de_la_luna', 'Calle de la Luna', 'road', False, [(-4650, -7565), (-4650, -6250), (-4700, -4760), (-4600, -2650)]),
    ('calle_de_los_arboles', 'Calle de los Árboles', 'road', False, [(-3560, -4700), (-3350, -4420), (-2500, -4200), (-1540, -4050), (-820, -4020)]),
    ('camino_de_la_represa', 'Camino de la Represa', 'road', False, [(4850, -3900), (5250, -3950), (5650, -4340)]),
    ('calle_del_noreste', 'Calle del Noreste', 'road', False, [(-3300, -10600), (-4200, -10350), (-5200, -10300), (-6150, -10200)]),
    ('camino_del_sureste', 'Camino del Sureste', 'road', True, [(0, -12480), (900, -11350)]),
]
# The avenue under the raised end of Línea 1, and the streets that leave the scene at its own crossings.
TERMINAL = [(1750, -4100), (2500, -4250), (3150, -4430), (3460, -4550), (3580, -4650), (3600, -4730), (3600, -4775), (3600, -4890), (3600, -5025)]
ROADS.append(('avenida_de_la_terminal', 'Avenida de la Terminal', 'artery', False, TERMINAL))
for k, (name, z) in enumerate((('Primera', 3), ('Segunda', 39), ('Tercera', 75), ('Cuarta', 183)), 1):
    ROADS.append((f'calle_{k}', f'Calle {name}', 'street', False, [(3290, OLD_SCENE['z']+z), (3500, OLD_SCENE['z']+z), (3760, OLD_SCENE['z']+z)]))
for k, (name, x) in enumerate((('Primero', 3), ('Segundo', 45), ('Tercero', 141), ('Cuarto', 183)), 1):
    ROADS.append((f'pasaje_{k}', f'Pasaje {name}', 'street', False, [(OLD_SCENE['x']+x, -5025), (OLD_SCENE['x']+x, -4900), (OLD_SCENE['x']+x, -4750)]))
TUNNELS = []  # id, name, road, x, from z, to z
TRAIL = [(2250, -16620), (1400, -16950), (620, -16900), (80, -17330), (80, -17600)]
BRIDGE_NAMES = {('avenida_independencia', 'rio_de_las_flores'): 'Puente Viejo', ('autopista_exterior', 'rio_de_las_flores'): 'Puente del Valle'}

# ---- Metro: id, name, colour, line, stations.
METRO = [
    ('linea_1_roja', 'Línea 1 Roja', '#d22f2f',
     [(-9200, -7500), (-8600, -7600), (-7600, -7560), (-6700, -7560), (-5900, -7850), (-4800, -7990), (-3800, -7900), (-3300, -7570), (-3300, -6300), (-3300, -4700), (-3130, -3950), (-2700, -3050), (-2420, -2450), (-2400, -2150),
      (-2400, -1400), (-2150, -1130), (-1500, -1300), (-700, -2150), (300, -3050)]+TERMINAL[:-1]+[(3600, -5050)],
     [('Terminal Norte Las Flores', -9200, -7500), ('Zona Rosa', -6700, -7560), ('Parque de las Montañas', -5900, -7850), ('Naciones Norte', -3300, -6300), ('Centro Financiero', -3300, -4700), ('Teatro Nacional', -2850, -3400),
      ('Mercado Central', -2400, -1529), ('Zona Franca', 300, -3050), ('Mercado Popular', 1750, -4100), ('Terminal Vieja Las Flores', 3600, -4899)]),
    ('linea_2_azul', 'Línea 2 Azul', '#2457c5',
     [(-5900, -7850), (-5870, -6900), (-5600, -5700), (-5000, -4850), (-4300, -4700), (-3300, -4700), (-1530, -4700), (350, -4745), (1000, -4760), (1180, -4200), (1050, -3000), (700, -1700), (300, -700)],
     [('Parque de las Montañas', -5900, -7850), ('Hospital', -5000, -4850), ('Centro Financiero', -3300, -4700), ('Independencia Este', -1530, -4700), ('Fábricas I', -250, -4725), ('Fábricas II', 350, -4745), ('Fábricas III', 1000, -4760),
      ('Zona Portuaria', 700, -1700), ('Muelles', 300, -700)]),
    ('linea_3_verde', 'Línea 3 Verde', '#1d8a4a',
     [(-980, -6460), (-1540, -6250), (-2300, -5600), (-3300, -4700), (-4000, -4200), (-4850, -3300), (-5500, -2420), (-4600, -2650), (-3200, -2830), (-2050, -3150), (-1540, -3650), (-1000, -3780), (-600, -3250), (-330, -2380), (-200, -1100)],
     [('El Barrio de los Chinos', -980, -6460), ('Centro Financiero', -3300, -4700), ('Parque de los Pioneros', -5500, -2420), ('Universidad Nacional', -1000, -3780), ('Puerto', -200, -1100)]),
]
RAIL = [('tren_puerto_aeropuerto', 'Tren Puerto - Central - Aeropuerto', [(160, -260), (260, -1100), (300, -2300), (-250, -3350), (-1150, -4300), (-2200, -4800), (-3120, -4830), (-2600, -5900), (-1700, -7200), (-1050, -8500), (-250, -9560),
                                                                       (170, -9760)],
         [('Estación de Carga del Puerto', 160, -260), ('Estación de Tren Universidad', -1150, -4300), ('Estación de Tren Central', -3120, -4830), ('Estación del Aeropuerto', 170, -9760)])]
FERRY = ('ferry_isla_de_oro', 'Transbordador a la Isla de Oro', [(-7350, -700), (-7700, 400), (-8600, 1600), (-9000, 1830)])

# ---- Port and airport.
PIERS = [('muelle_central', 'Muelle Central', (0, -60), (0, 620), 60), ('muelle_oeste', 'Muelle Oeste', (-330, -40), (-330, 560), 46), ('muelle_van_der_meer', 'Muelle Van der Meer', (330, -40), (330, 560), 46)]
BASIN = (-560, 200, 560, 1400, -16)  # Dredged water around the piers: x0, z0, x1, z1, height.
RUNWAY = dict(id='pista', name='Pista 09/27', a=(-1400, -10350), b=(1400, -10350), width=45, height=41)

# ---- Scenes: id, name, place, north-west corner, size, ground, why.
SCENES = [
    ('terminal_vieja_las_flores', 'Terminal Vieja Las Flores', 'old_las_flores', (3507, -5010), (186, 186), 'urban', 'It exists: target/usd_city_stage, with the last stop of Línea 1 over the avenue, the street market and the first hill of houses.'),
    ('mercado_central', 'Mercado Central', 'mercado_central', (-2560, -1700), (320, 300), 'urban', 'A market with a front of glass and steel under Línea 1, and the first street to build with the new kit.'),
    ('centro_financiero', 'Plaza de la Constitución', 'plaza_de_la_constitucion', (-3800, -5250), (800, 620), 'urban', 'The towers, the palace and the square where the three metro lines meet show the new city at its richest.'),
    ('vieja_las_flores', 'Puente Viejo', 'old_las_flores', (3780, -5130), (480, 480), 'urban', 'Adobe houses on both banks of the river are the oldest place of the story and the opposite of the centre.'),
    ('muelles', 'Muelles del puerto', 'puerto_de_las_flores', (-450, -350), (900, 1000), 'ocean', 'Ships, cranes and containers at the end of the central axis, with the sea on three sides.'),
    ('terminal_aerea', 'Terminal del aeropuerto', 'aeropuerto_internacional_de_las_flores', (-450, -10450), (900, 800), 'urban', 'Terminal and runway with the whole wall of the Andes behind them: the first view of every visitor.'),
    ('bahia', 'Paseo de la Bahía de las Olas', 'bahia_de_las_olas', (-7400, -1120), (700, 560), 'beach', 'Surf, food stalls and the coast road around a round bay, for daylight and for a warm night.'),
    ('fabricas', 'Barrio junto a la Electra', 'electra_battery_factory', (1050, -7560), (600, 520), 'urban', 'Houses against the wall of a battery factory show what the city costs.'),
    ('pantanos', 'Pasarela de los pantanos', 'forest_and_swamps', (-10300, -3000), (500, 500), 'swamp', 'Flooded forest with a boardwalk: the only dense nature scene, and a close horizon is cheap to draw.'),
    ('represa_rio_grande', 'Represa Río Grande', 'rio_grande_dam', (3000, -17300), (1000, 1000), 'rock', 'A wall of concrete between a mountain lake and a fall, with the city far below.'),
    ('san_pedro', 'San Pedro de los Pescadores', 'san_pedro_de_los_pescadores', (10060, -11750), (640, 420), 'desert', 'A thin green line of river and boats in the open desert, where the smugglers pass.'),
    ('valle', 'Campos del Valle Agrícola', 'agricultural_valley', (3400, -7300), (900, 600), 'farmland', 'Irrigated fields between the river and the first factories, with the Andes to the north.'),
]

# Names in the lore where the picture has another one.
LORE_NAMES = {
    'red_district': 'Red District',
    'universidad_internacional_de_las_flores': 'Universidad Internacional de Las Flores',
    'universidad_nacional_de_las_flores': 'Universidad Nacional de Las Flores',
    'bolsa_de_valores_las_flores': 'Bolsa de Valores Las Flores',
    'central_police_station': 'The central police station',
    'circunvalacion_las_flores': 'Circunvalación Las Flores',
    'city_council_palace': 'The City Council Palace',
    'financial_district': 'Financial District',
    'las_flores_free_city': 'Las Flores Free City',
    'the_governor_offices': 'The Governor Offices',
    'world_trade_center': 'World Trade Center Las Flores',
    'far_south': 'Far South',
    'forest_and_swamps': 'Forest and Swamps',
    'electra_battery_factory': 'Electra Battery Factory',
    'mercado_popular_las_flores': 'Mercado Popular Las Flores',
    'neighborhoods_near_factories': 'Neighborhoods Near Factories',
    'andean_mountains': 'Andean Mountains',
    'luz_del_rio_energy_plant': 'Luz del Río energy plant',
    'minera_estrella_andes_mine': 'Minera Estrella Andes Mine',
    'minera_estrella_valley_mine': 'Minera Estrella Valley Mine',
    'rio_grande_dam': 'Rio Grande Dam',
    'van_der_meer_group_northern_mine': 'Van der Meer Group Northern Mine',
    'electric_vehicle_zone': 'Electric Vehicle Zone',
    'north_las_flores': 'North Las Flores',
    'colegio_chino_latino': 'Colegio Chino Latino',
    'northeast': 'Northeast',
    'vista_del_sol': 'Vista Del Sol',
    'pacific_coast': 'Pacific Coast',
    'centro_empresarial_chino_latino': 'Centro Empresarial Chino Latino',
    'parque_de_atracciones_las_flores': 'Parque de Atracciones Las Flores',
    'port_area': 'Port Area',
    'agricultural_valley': 'Agricultural Valley',
    'community_center_south': 'Community Center South',
    'old_las_flores': 'Old Las Flores',
    'san_miguel_dam': 'San Miguel Dam',
    'south_las_flores': 'South Las Flores',
    'van_der_meer_southern_mine': 'Van der Meer Group Southern Mine',
    'aeropuerto_internacional_de_las_flores': 'Aeropuerto Internacional de Las Flores',
    'camino_verde': 'Camino Verde Neighborhood',
    'sierra_verde_park': 'Sierra Verde Park',
    'southeast': 'Southeast',
}

# The street kit of a scene in town. A scene in nature has none.
KITS = dict(vieja=('terminal_vieja_las_flores', 'vieja_las_flores', 'muelles', 'bahia', 'fabricas', 'san_pedro'), nueva=('mercado_central', 'centro_financiero', 'terminal_aerea'))

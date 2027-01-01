"""The map of Las Flores as typed by hand: where everything is. build.py makes the terrain, the files and the picture of it.

Points are (x, z) in metres. x grows to the east and z to the south, so the north is a smaller z.
"""
FRAME = dict(x0=-34000, z0=-36000, x1=38000, z1=16000)
STEP = 20  # Metres for one pixel of height.png and ground.png.
FINE = 5  # The same for the patches in scenes/, which reach PATCH_EDGE metres past the scene on each side.
PATCH_EDGE = 200

# ---- The coast, from the north-west to the south-east. The land is north of it.
COAST = [(-34400, -13900), (-33000, -13300), (-31500, -11900), (-30200, -11900), (-28900, -12700), (-27700, -12500), (-26600, -10500), (-25500, -9300), (-24300, -9400), (-23200, -10250), (-22000, -10200), (-20900, -9000),
         (-19700, -7950), (-18500, -7460), (-17600, -7160), (-16900, -6840), (-16450, -6820), (-16050, -7060), (-15350, -7000), (-14650, -6580), (-14150, -5960), (-13700, -5580), (-12900, -5220), (-11900, -4770), (-10900, -4350),
         (-9900, -3990), (-9000, -3690), (-7500, -3050), (-6000, -2250), (-4500, -1850), (-3000, -1150), (-1700, -450), (-700, -50), (0, 0), (600, 60), (1200, 420), (1800, 950), (2600, 1330), (3500, 1400), (4300, 1250),
         (5600, 1250), (7200, 1750), (8600, 2650), (9900, 4500), (11300, 5750), (12600, 5700), (13900, 4900), (15400, 5250), (16900, 7000), (18600, 8700), (20000, 8800), (21400, 7900), (23000, 8100), (24800, 10300), (26600, 12100),
         (28300, 12200), (30000, 11300), (31800, 11500), (33600, 13700), (35600, 14700), (38400, 14700)]
ISLAND = [(-18330, -5000), (-18000, -5270), (-17500, -5220), (-16950, -5120), (-16500, -4670), (-16350, -4160), (-16750, -3970), (-17350, -4260), (-17800, -4190), (-18200, -4500)]
BEACHES = [('Playa de la Bahía', -16300, -14300), ('Playa de los Vientos', -13900, -9000), ('Playa del Delta', 3700, 8200), ('Playa Larga', 20300, 24400), ('Playa del Oeste', -24200, -21200)]
CLIFFS = [(-33000, -24500, 45), (9200, 20000, 55), (25400, 36000, 60)]  # From x, to x, metres high.

# ---- Height of the plain by distance from the coast, before valleys, hills and texture.
PROFILE = [(0, 1.5), (300, 4), (1000, 7), (2000, 13), (3500, 19), (5000, 24), (7000, 28), (10000, 34), (14000, 46), (20000, 62), (30000, 80)]
# The mountains begin at the FOOT. From there to the north edge the land rises as RISE says: share of the way, metres above the plain.
FOOT = [(-34000, -19000), (-22000, -16600), (-12000, -14300), (-4000, -12800), (6000, -12300), (16000, -13300), (23000, -14300), (30000, -13600), (38000, -12000)]
RISE = [(0, 0), (.08, 30), (.16, 95), (.28, 270), (.42, 590), (.56, 970), (.7, 1400), (.84, 1900), (.94, 2230), (1, 2400)]
HILLS = [  # name, x, z, radius in x, radius in z, metres high
    ('Cerro Dorado', -17350, -4730, 800, 480, 112),
    ('Loma del Sol', -14450, -16650, 900, 600, 60),
    ('Cerro San Miguel Norte', 24900, -7760, 400, 340, 48),
    ('Cerro San Miguel Sur', 25000, -6480, 440, 340, 48),
    ('Lomas de la Costa', 13500, 1900, 3600, 900, 90),
    ('Lomas Secas', 20500, 2300, 3300, 1500, 130)]
# The scene that exists: corner, size and height of its level ground, and the hill of houses behind it.
OLD_SCENE = dict(x=22507, z=-7510, size=186, height=33)
OLD_HILL = ('Loma Vieja', 22600, -7692, 260, 157, 41)
PEAKS = [('Las Tres Montañas, oeste', 19420, -30230, 420), ('Las Tres Montañas, centro', 19880, -30410, 570), ('Las Tres Montañas, este', 20340, -30230, 285)]

# ---- Water: (x, z, water level, width), from the source down to the sea.
RIVER = [(24000, -35990, 2350, 8), (24350, -34300, 1990, 10), (23900, -32700, 1590, 12), (23550, -31500, 1290, 15), (23360, -30360, 1118, 18), (23300, -29510, 1082, 20),
         (23560, -28910, 1005, 21), (23700, -27500, 860, 23), (23000, -26000, 705, 25), (22500, -24500, 570, 27), (22900, -23000, 450, 29), (22500, -21000, 325, 31), (22900, -19000, 225, 33), (22700, -17000, 145, 35),
         (23100, -15000, 95, 37), (23500, -13000, 66, 40), (23300, -11600, 52, 43), (23680, -10650, 45, 46), (23170, -9650, 40, 50), (23290, -8750, 35.5, 54), (23060, -7900, 31.5, 58), (22830, -7150, 28, 62),
         (22400, -6300, 25.5, 66), (21300, -5750, 23.5, 68), (19500, -5400, 20.5, 71), (17700, -4350, 17.5, 74), (15800, -4350, 15, 77), (14000, -3300, 12, 80), (12000, -3300, 9.5, 84), (10200, -2250, 7, 88),
         (8300, -2200, 5, 92), (6500, -1100, 3, 97), (4800, -950, 1.8, 102), (3500, -250, 1, 106), (2800, 350, .6, 110)]
EAST = [(34000, -35990, 2300, 6), (33600, -32500, 1800, 8), (34200, -28500, 1230, 10), (33500, -24500, 740, 12), (33900, -20500, 400, 14), (33000, -16500, 220, 16), (32100, -12800, 165, 17), (31430, -9800, 141, 18),
        (31000, -8900, 134, 19), (29900, -8700, 120, 20), (28700, -9400, 104, 21), (27600, -8900, 86, 22), (26800, -8200, 65, 24), (26200, -7800, 51, 26), (25450, -7200, 39.5, 27), (24750, -7100, 33.5, 28),
        (24000, -6980, 29.5, 30), (23300, -6680, 27.2, 32)]
# Side valleys in the high mountains, as x, z, height. The mountains rise from them as from a river, and the roads to the mines and the dam lie in them.
BENCHES = [[(21900, -16500, 150), (22100, -19000, 240), (21850, -21000, 342), (22250, -23000, 468), (21950, -24500, 590), (22400, -26000, 725), (22950, -27400, 865), (22850, -28600, 1000), (22960, -29350, 1085)],
           [(22960, -29350, 1085), (22300, -29120, 1120), (21330, -29300, 1185), (20650, -29500, 1240), (19900, -29640, 1295), (18680, -29480, 1385)],
           [(23560, -28910, 1012), (24000, -28930, 1040), (24420, -29120, 1080), (25080, -29170, 1130)]]
EAST_ENDS = (22560, -6480)
DELTA = [[(2350, 650, .4, 62), (1950, 1000, .2, 66), (1750, 1500, 0, 74)], [(2780, 850, .4, 70), (2700, 1300, .2, 76), (2750, 1900, 0, 86)],
         [(3350, 650, .4, 58), (3850, 1000, .2, 62), (4200, 1700, 0, 70)]]
LAKES = [dict(id='lago_rio_grande', name='Lago Río Grande', dam='rio_grande_dam', level=1152, wall=((22850, -29500), (23750, -29500))),
         dict(id='lago_san_miguel', name='Lago San Miguel', dam='san_miguel_dam', level=54, wall=((24760, -7560), (24760, -6650)))]

# ---- Districts. An arc is a border between two corners, and neighbours share it, so nothing overlaps.
ARCS = {
    'pacific_north_west': [(-18300, -8640), (-17200, -8150), (-16300, -8200), (-15300, -8060), (-14500, -7520)],
    'pacific_central': [(-14500, -7520), (-13900, -6760), (-12800, -6200), (-11000, -5440), (-9300, -4770), (-8650, -4580)],
    'central_west': [(-14500, -7520), (-15000, -8420), (-15050, -10040)],
    'central_north': [(-15050, -10040), (-15080, -11650), (-15050, -13340), (-14900, -14080)],
    'north_northeast': [(-14900, -14080), (-15300, -14690), (-15800, -15190)],
    'north_rest': [(-15800, -15190), (-17000, -15820), (-18600, -16260), (-19400, -15580), (-19450, -13500), (-18900, -11880), (-17500, -10920), (-16000, -10220), (-15050, -10040)],
    'northeast_rest': [(-15800, -15190), (-16000, -16320), (-15600, -17360), (-14400, -17480), (-12600, -16860), (-11200, -16100), (-10600, -15360)],
    'city': [(-11900, -6840), (-9900, -6010), (-9340, -6310), (-9300, -8840), (-9330, -11150), (-9800, -11780), (-11900, -12680), (-13800, -13420), (-14340, -13160), (-14400, -10880), (-14340, -8360), (-13900, -7670), (-11900, -6840)],
    'central_northeast': [(-14900, -14080), (-14300, -14240), (-12500, -13570), (-10600, -12760)],
    'northeast_east': [(-10600, -15360), (-10550, -14140), (-10600, -12760)],
    'central_open': [(-10600, -12760), (-9700, -12380), (-8800, -11990)],
    'central_southeast': [(-8800, -11990), (-8680, -10800), (-8650, -9600)],
    'central_industrial': [(-8650, -9600), (-8640, -7000), (-8650, -4580)],
    'industrial_port': [(-8650, -4580), (-7000, -3900), (-4000, -2570), (-1500, -1820), (0, -1600), (1400, -1250), (2500, -900)],
    'industrial_east': [(2500, -900), (2560, -1700), (2500, -2700)],
    'industrial_southeast': [(-8650, -9600), (-8000, -8600), (-7000, -6800), (-5500, -5350), (-4000, -4350), (-2000, -3560), (0, -3080), (1500, -2850), (2500, -2700)],
    'southeast_rest': [(2500, -2700), (2650, -4500), (2350, -6900), (1000, -7450), (-2000, -7550), (-4600, -7750), (-6600, -9000), (-7900, -10900), (-8800, -11990)],
    'port_south': [(2500, -900), (3200, -930), (3900, -880)],
    'south': [(4300, -500), (4350, -2600), (5000, -4900), (8000, -6100), (12000, -7500), (16000, -8900), (19300, -10300), (20900, -12300), (23000, -13200), (25300, -12600), (26400, -10600), (27200, -8500), (27000, -6300), (25500, -4600),
        (22000, -2700), (17000, -1000), (12000, -100), (8000, 800), (5300, 700), (4300, -500)],
    'old_town': [(21350, -7000), (21500, -8000), (22300, -8650), (23600, -8600), (24700, -8250), (25350, -7300), (25150, -6000), (24200, -5350), (22900, -5250), (21800, -5600), (21350, -7000)],
    'los_andes': [(22800, -28780), (21300, -28940), (20000, -29360), (18450, -29310), (18300, -29810), (19200, -30030), (19880, -30510), (20600, -30040), (22200, -29710), (24000, -29620), (25300, -29580), (25400, -29030), (24500, -28810),
        (22800, -28780)],
    'far_south': [(30800, -10500), (32200, -10700), (33000, -10300), (33100, -9100), (32300, -8450), (31200, -8550), (30650, -9200), (30800, -10500)],
    'coast_west': [(-18300, None), (-18300, -8640)], 'coast_middle': [(-8650, None), (-8650, -4580)], 'coast_east': [(3900, None), (3900, -880)],
}
# A '-' walks the arc backwards. 'shore:a:b' is the coast from x = a to x = b.
DISTRICTS = [
    # id, name, name in Spanish, lore km2, what it is, height in the lore, arcs, arcs of a hole
    ('city', 'City District', 'Distrito Ciudad (El Centro)', 30, 'centre', (10, 30), ['city'], []),
    ('central', 'Central District (Suburbs)', 'Distrito Central', 15, 'houses', (5, 20),
     ['central_west', 'central_north', 'central_northeast', 'central_open', 'central_southeast', 'central_industrial', '-pacific_central'], ['city']),
    ('north', 'North District', 'Distrito Norte', 20, 'houses', (5, 15), ['central_north', 'north_northeast', 'north_rest'], []),
    ('northeast', 'Northeast District', 'Distrito Noreste', 15, 'houses', (10, 30), ['central_northeast', '-northeast_east', '-northeast_rest', '-north_northeast'], []),
    ('industrial', 'Industrial Zone District', 'Zona Industrial', 20, 'industry and houses', (20, 50), ['industrial_port', 'industrial_east', '-industrial_southeast', 'central_industrial'], []),
    ('southeast', 'Southeast District', 'Distrito Sureste', None, 'airport', (10, 30), ['central_southeast', 'industrial_southeast', 'southeast_rest'], []),
    ('port', 'Port District', 'Distrito Portuario', 15, 'port', (0, 5), ['shore:-8650:3900', 'coast_east', '-port_south', '-industrial_port', '-coast_middle'], []),
    ('pacific', 'Pacific Coast District', 'Costa Pacífica', 10, 'beach towns', (0, 5), ['shore:-18300:-8650', 'coast_middle', '-pacific_central', '-pacific_north_west', '-coast_west'], []),
    ('south', 'South District', 'Distrito Sur', None, 'old town and farms', (10, 30), ['south'], []),
    ('los_andes', 'Los Andes District', 'Los Andes', 5, 'mountain', (1500, 3000), ['los_andes'], []),
    ('far_south', 'Far South District', 'Extremo Sur', 5, 'desert', (100, 200), ['far_south'], []),
]
OLD_TOWN = ('old_town', 10)  # Vieja Las Flores is a part of the South District: its border, and its area in the lore.

# ---- Places: folder of the lore, x, z, kind, way the front looks, name in Spanish for the picture.
PLACES = {
    'city': [
        ('avenida_de_las_naciones', -11300, -10940, 'transport', 'south', 'Avenida de las Naciones'),
        ('avenida_independencia', -12300, -9340, 'transport', 'east', 'Avenida Independencia'),
        ('bolsa_de_valores_las_flores', -11120, -9660, 'commerce', 'west', 'Bolsa de Valores'),
        ('central_police_station', -12080, -10470, 'government', 'east', 'Central de Policía'),
        ('centro_cultural_chino_latino', -10130, -9550, 'culture', 'south', 'Centro Cultural Chino-Latino'),
        ('centro_empresarial', -10830, -9400, 'commerce', 'west', 'Centro Empresarial'),
        ('circunvalacion_las_flores', -14120, -9920, 'transport', 'south', 'Circunvalación'),
        ('city_council_palace', -11560, -9910, 'government', 'south', 'Palacio del Concejo'),
        ('financial_district', -10760, -9750, 'neighbourhood', 'west', 'Distrito Financiero'),
        ('la_casa_de_la_musica', -10700, -7980, 'culture', 'south', 'La Casa de la Música'),
        ('las_flores_free_city', -12650, -11430, 'landmark', 'south', 'Las Flores Ciudad Libre'),
        ('linea_1_roja', -11300, -11890, 'transport', 'south', 'Línea 1 Roja'),
        ('museo_de_arte_moderno', -10620, -7610, 'culture', 'north', 'Museo de Arte Moderno'),
        ('museo_de_historia_natural', -12250, -8760, 'culture', 'south', 'Museo de Historia Natural'),
        ('plaza_de_la_constitucion', -11560, -9700, 'landmark', 'south', 'Plaza de la Constitución'),
        ('teatro_nacional', -10500, -7900, 'culture', 'south', 'Teatro Nacional'),
        ('the_governor_offices', -11760, -9880, 'government', 'east', 'Oficinas del Gobernador'),
        ('world_trade_center', -11120, -9460, 'landmark', 'west', 'World Trade Center')],
    'central': [
        ('el_barrio_de_los_chinos', -8980, -10270, 'neighbourhood', 'west', 'El Barrio de los Chinos'),
        ('embajada_de_china', -14760, -10980, 'government', 'south', 'Embajada de China'),
        ('mall_del_valle', -12050, -6390, 'commerce', 'south', 'Mall del Valle'),
        ('mercado_central', -10430, -5840, 'commerce', 'east', 'Mercado Central'),
        ('parque_de_las_montanas', -14080, -13830, 'nature', 'southeast', 'Parque de las Montañas'),
        ('red_district', -9060, -5890, 'neighbourhood', 'east', 'Distrito Rojo'),
        ('universidad_internacional_de_las_flores', -14720, -12160, 'education', 'east', 'Universidad Internacional'),
        ('universidad_nacional_de_las_flores', -8980, -7610, 'education', 'west', 'Universidad Nacional'),
        ('zona_rosa', -14680, -13140, 'neighbourhood', 'east', 'Zona Rosa')],
    'north': [
        ('electric_vehicle_zone', -15750, -14370, 'industry', 'south', 'Zona de Vehículos Eléctricos'),
        ('mall_de_las_estrellas', -16450, -12530, 'commerce', 'south', 'Mall de las Estrellas'),
        ('north_las_flores', -17650, -13630, 'neighbourhood', 'east', 'Norte Las Flores'),
        ('paseo_de_las_estrellas', -15700, -11890, 'transport', 'east', 'Paseo de las Estrellas')],
    'northeast': [
        ('colegio_chino_latino', -12900, -14550, 'education', 'south', 'Colegio Chino-Latino'),
        ('meadowbrook_estates', -13700, -15160, 'neighbourhood', 'south', 'Meadowbrook Estates'),
        ('northeast', -12200, -15500, 'neighbourhood', 'south', 'Noreste (Zona Rica)'),
        ('universidad_del_valle', -11620, -14420, 'education', 'south', 'Universidad del Valle'),
        ('vista_del_sol', -14350, -16340, 'neighbourhood', 'south', 'Vista del Sol')],
    'industrial': [
        ('electra_battery_factory', -5150, -4250, 'industry', 'west', 'Fábrica de Baterías Electra'),
        ('linea_2_azul', -6650, -5900, 'transport', 'east', 'Línea 2 Azul'),
        ('mercado_popular_las_flores', 1700, -2100, 'commerce', 'north', 'Mercado Popular'),
        ('neighborhoods_near_factories', -7950, -5950, 'neighbourhood', 'west', 'Barrios de las Fábricas'),
        ('zona_franca', -420, -2130, 'commerce', 'west', 'Zona Franca')],
    'southeast': [
        ('aeropuerto_internacional_de_las_flores', 0, -5750, 'transport', 'south', 'Aeropuerto Internacional'),
        ('camino_verde', -3100, -4850, 'neighbourhood', 'south', 'Camino Verde'),
        ('sierra_verde_park', 620, -4550, 'nature', 'south', 'Parque Sierra Verde'),
        ('southeast', -4600, -6900, 'neighbourhood', 'south', 'Sureste')],
    'port': [
        ('acuario_las_flores', 1400, -350, 'leisure', 'east', 'Acuario Las Flores'),
        ('centro_empresarial_chino_latino', -850, -1400, 'commerce', 'south', 'Centro Empresarial Chino-Latino'),
        ('linea_3_verde', -4200, -2380, 'transport', 'south', 'Línea 3 Verde'),
        ('parque_de_atracciones_las_flores', 1850, -650, 'leisure', 'west', 'Parque de Atracciones'),
        ('port_area', -2350, -1500, 'neighbourhood', 'south', 'Zona Portuaria'),
        ('puerto_de_las_flores', 0, -130, 'transport', 'south', 'Puerto de Las Flores')],
    'pacific': [
        ('bahia_de_las_olas', -15050, -7100, 'neighbourhood', 'south', 'Bahía de las Olas'),
        ('isla_de_oro', -17450, -4540, 'leisure', 'north', 'Isla de Oro'),
        ('pacific_coast', -13000, -5800, 'neighbourhood', 'south', 'Costa Pacífica'),
        ('playa_de_los_vientos', -11600, -4790, 'nature', 'south', 'Playa de los Vientos')],
    'south': [
        ('agricultural_valley', 11000, -3100, 'nature', 'east', 'Valle Agrícola'),
        ('community_center_south', 22330, -6850, 'culture', 'north', 'Centro Comunitario Sur'),
        ('old_las_flores', 23130, -7480, 'landmark', 'west', 'Vieja Las Flores'),
        ('san_miguel_dam', 24750, -7100, 'industry', 'west', 'Represa San Miguel'),
        ('south_las_flores', 22100, -8350, 'neighbourhood', 'east', 'Sur Las Flores'),
        ('van_der_meer_southern_mine', 24330, -5970, 'industry', 'west', 'Mina Sur Van der Meer')],
    'los_andes': [
        ('andean_mountains', 20750, -29840, 'nature', 'south', 'Los Andes'),
        ('las_tres_montanas', 19880, -29940, 'nature', 'south', 'Las Tres Montañas'),
        ('luz_del_rio_energy_plant', 23780, -28980, 'industry', 'south', 'Central Luz del Río'),
        ('minera_estrella_andes_mine', 18600, -29590, 'industry', 'south', 'Mina Andes, Minera Estrella'),
        ('minera_estrella_valley_mine', 25130, -29310, 'industry', 'south', 'Mina del Valle, Minera Estrella'),
        ('resort_del_bosque', 22180, -29170, 'leisure', 'south', 'Resort del Bosque'),
        ('rio_grande_dam', 23300, -29500, 'industry', 'south', 'Represa Río Grande'),
        ('sendero_del_puma', 20420, -29510, 'nature', 'south', 'Sendero del Puma'),
        ('van_der_meer_group_northern_mine', 21330, -29310, 'industry', 'south', 'Mina Norte Van der Meer'),
        ('vinicola_la_hacienda', 24420, -29230, 'leisure', 'south', 'Vinícola La Hacienda')],
    'far_south': [
        ('far_south', 32450, -9200, 'nature', 'north', 'Extremo Sur'),
        ('san_pedro_de_los_pescadores', 31590, -9750, 'neighbourhood', 'west', 'San Pedro de los Pescadores')],
    None: [
        ('forest_and_swamps', -18050, -10090, 'nature', 'south', 'Bosque y Pantanos'),
        ('rio_de_las_flores', 22950, -9100, 'nature', 'south', 'Río de las Flores')],
}
# Farms and hamlets along the drive. They are not in the lore, so they are `invented` in map.json. All lie in the South District.
FARMS = [
    ('hacienda_san_isidro', 6100, -3100, 'industry', 'south', 'Hacienda San Isidro'),
    ('el_cruce', 5250, -1500, 'neighbourhood', 'north', 'El Cruce'),
    ('parador_el_descanso', 8500, -3390, 'commerce', 'south', 'Parador El Descanso'),
    ('santa_rosa', 9700, -900, 'neighbourhood', 'north', 'Santa Rosa'),
    ('vivero_las_dalias', 10300, -4750, 'industry', 'south', 'Vivero Las Dalias'),
    ('los_molles', 12300, -3680, 'neighbourhood', 'north', 'Los Molles'),
    ('hacienda_las_amapolas', 13900, -6300, 'industry', 'south', 'Hacienda Las Amapolas'),
    ('hacienda_el_molino', 14400, -2150, 'industry', 'north', 'Hacienda El Molino'),
    ('capilla_del_camino', 15150, -5290, 'culture', 'south', 'Capilla del Camino'),
    ('la_acequia', 16900, -7250, 'neighbourhood', 'south', 'La Acequia'),
    ('silos_del_valle', 19950, -7130, 'industry', 'south', 'Silos del Valle'),
    ('hacienda_la_esperanza', 18800, -3750, 'industry', 'north', 'Hacienda La Esperanza')]
ON_WATER = ('rio_grande_dam', 'san_miguel_dam', 'rio_de_las_flores')

# ---- Roads. The class sets the width and the steepest grade. 'route' finds its own way over the hills between the points.
CLASSES = {'highway': (28, .07), 'artery': (26, .09), 'road': (14, .11), 'mountain': (9, .14), 'street': (6, .09), 'track': (6, .1)}
# Kilometres per hour for the time of a drive. In town means in a district of the city, or in Vieja Las Flores.
SPEED = dict(town=40, highway=100, artery=80, road=60, track=30)
RING = [(-11900, -7050), (-10400, -6430), (-9900, -6280), (-9570, -6550), (-9540, -7840), (-9530, -9130), (-9560, -10940), (-9950, -11630), (-11300, -12210), (-13500, -13080), (-14080, -12950), (-14130, -11670), (-14120, -9920),
        (-14080, -8450), (-13700, -7830), (-11900, -7050)]
ROADS = [
    ('avenida_de_las_naciones', 'Avenida de las Naciones', 'artery', False, [(-11300, -16940), (-11300, -15940), (-11300, -14040), (-11300, -12210), (-11300, -10940), (-11300, -9340), (-11130, -8520), (-10700, -7450), (-10420, -6740), (-10400, -6430), (-10400, -5680), (-10400, -5180),
        (-10400, -4610)]),
    ('avenida_independencia', 'Avenida Independencia', 'artery', False, [(-13900, -13530), (-13870, -12570), (-13600, -11260), (-12950, -9800), (-12300, -9340), (-11300, -9340), (-9530, -9340), (-8650, -9050), (-8050, -8000), (-7300, -6650), (-6000, -5350), (-4000, -4050), (-2000, -3250),
        (0, -2650)]),
    ('circunvalacion_las_flores', 'Circunvalación de Las Flores', 'artery', False, RING),
    ('carretera_del_valle', 'Carretera del Valle', 'artery', False, [(0, -2650), (1300, -2420), (2700, -2300), (4800, -2050), (6600, -2350), (8400, -3200), (10300, -3450), (12100, -4350), (14100, -4550), (16000, -5500), (17900, -5650), (19500, -6550), (20900, -6950), (21800, -7330),
        (22180, -7363), (22290, -7363), (22440, -7363), (22600, -7363), (22740, -7363), (22800, -7363), (23250, -7300)]),
    ('bulevar_progreso', 'Bulevar Progreso', 'artery', False, [(-13730, -7850), (-12850, -8560), (-12000, -9120), (-11300, -9340), (-10300, -9840), (-9540, -10190), (-8900, -10160)]),
    ('avenida_esperanza', 'Avenida Esperanza', 'artery', False, [(-13730, -7850), (-12600, -7810), (-11200, -7430), (-10050, -7290), (-9540, -7590), (-8820, -7670)]),
    ('paseo_de_las_estrellas', 'Paseo de las Estrellas', 'artery', False, [(-10050, -7290), (-10400, -7680), (-10950, -7930), (-12200, -8560), (-13400, -9580), (-14120, -10420), (-15000, -11300), (-15700, -11890), (-16700, -12800), (-17350, -13760), (-17200, -14500)]),
    ('costanera', 'Costanera', 'artery', False, [(-18200, -7960), (-17200, -7560), (-16550, -7560), (-16000, -7750), (-15200, -7530), (-14500, -7070), (-13950, -6340), (-13000, -5650), (-11900, -5160), (-10400, -4610), (-9000, -4140), (-7000, -3250), (-4500, -2200),
        (-2000, -1130), (0, -620)]),
    ('avenida_del_puerto', 'Avenida del Puerto', 'artery', False, [(-9570, -6550), (-8800, -5500), (-7800, -4700), (-5600, -3600), (-2900, -2050), (-1200, -1250), (0, -620)]),
    ('corredor_logistico', 'Corredor Logístico', 'highway', False, [(0, -230), (0, -620), (30, -1700), (0, -2650), (-60, -4200), (0, -5550)]),
    ('carretera_del_norte', 'Carretera del Norte', 'artery', False, [(0, -5550), (1200, -5560), (1880, -6200), (1700, -7700), (700, -10200), (300, -13000)]),
    ('carretera_del_aeropuerto', 'Carretera del Aeropuerto', 'artery', False, [(-9560, -10940), (-8600, -10300), (-7300, -8700), (-5600, -7000), (-3700, -5600), (-2000, -5350), (0, -5550)]),
    ('avenida_bilingue', 'Avenida Bilingüe', 'road', False, [(-11300, -14040), (-12200, -14230), (-13000, -14450), (-13700, -15000), (-14150, -15980), (-14500, -16300)]),
    ('camino_del_parque', 'Camino del Parque', 'road', False, [(-17200, -14500), (-16600, -14540), (-15750, -14240), (-14900, -13780), (-14080, -13650), (-13900, -13530), (-13870, -13150)]),
    ('calle_de_las_fabricas', 'Calle de las Fábricas', 'road', False, [(-8700, -6900), (-7950, -6150), (-7300, -5300), (-5800, -4500), (-4900, -4050), (-4000, -4050)]),
    ('avenida_del_delta', 'Avenida del Delta', 'road', False, [(0, -620), (900, -480), (1550, -600), (2050, -1000), (2000, -2350)]),
    ('calle_del_mercado', 'Calle del Mercado', 'road', False, [(-12050, -7110), (-12080, -6250), (-11900, -6080), (-10400, -5480)]),
    ('autopista_exterior', 'Autopista de Circunvalación Exterior', 'highway', True, [(-33990, -16900), (-26500, -17400), (-19990, -18420), (-16500, -18420), (-13900, -17740), (-11300, -16940), (-5500, -14300), (300, -13000), (8000, -12300), (16000, -12900), (21900, -14000), (26500, -12700), (29000, -10800),
        (30050, -7700), (33500, -6100), (37990, -3300)]),
    ('carretera_del_rio', 'Carretera del Río', 'road', False, [(22290, -7363), (22275, -7750), (22310, -8200), (22330, -9500), (21900, -11500), (21700, -13000), (21900, -14000)]),
    ('carretera_del_desierto', 'Carretera del Desierto', 'road', True, [(23250, -7300), (23850, -6400), (24330, -6150), (26600, -6400), (30050, -7700)]),
    ('camino_de_san_pedro', 'Camino de San Pedro', 'road', True, [(30050, -7700), (31750, -8600), (31740, -9650), (32400, -9350)]),
    ('carretera_de_los_andes', 'Carretera de los Andes', 'mountain', True, [(21900, -14000), (22050, -17500), (21900, -21000), (21900, -24500), (22600, -27000), (22960, -29350)]),
    ('camino_de_las_minas', 'Camino de las Minas', 'mountain', True, [(22960, -29350), (22200, -29110), (21330, -29230), (19880, -29690), (18650, -29510)]),
    ('camino_de_la_vina', 'Camino de la Viña', 'mountain', True, [(22960, -29350), (23850, -28940), (24420, -29150), (25100, -29210)]),
    ('camino_de_los_pantanos', 'Camino de los Pantanos', 'road', False, [(-17200, -7560), (-17650, -8880), (-17880, -10020), (-17500, -11220), (-17000, -12120), (-16700, -12800)]),
    ('calle_del_sol', 'Calle del Sol', 'road', False, [(-10000, -9340), (-10000, -9970), (-10000, -11650)]),
    ('calle_de_la_luna', 'Calle de la Luna', 'road', False, [(-12650, -12740), (-12650, -11430), (-12700, -9960), (-12600, -7810)]),
    ('calle_de_los_arboles', 'Calle de los Árboles', 'road', False, [(-11560, -9340), (-11350, -9080), (-10500, -8520), (-9540, -7990), (-8820, -7670)]),
    ('calle_del_noreste', 'Calle del Noreste', 'road', False, [(-11300, -15240), (-12200, -15350), (-13200, -15700), (-14150, -15980)]),
    ('camino_de_la_represa', 'Camino de la Represa', 'road', False, [(23850, -6400), (24250, -6450), (24650, -6840)]),
    ('camino_del_sureste', 'Camino del Sureste', 'road', False, [(-3700, -5600), (-4500, -6750), (-4200, -9500), (-5500, -14300)]),
    ('camino_de_la_acequia', 'Camino de la Acequia', 'track', False, [(4800, -2050), (5300, -3000), (7800, -3950), (10300, -4900), (13900, -6150), (16900, -7100), (19800, -8100), (22310, -8200)]),
    ('camino_de_los_molinos', 'Camino de los Molinos', 'track', False, [(4800, -2050), (5300, -1300), (5700, -200), (7600, -200), (9700, -750), (12000, -1500), (14400, -2000), (16500, -3000), (18800, -3900), (21000, -4700), (22500, -5400), (23850, -6400)]),
    ('camino_de_san_isidro', 'Camino de San Isidro', 'track', False, [(8400, -3200), (8150, -4080)]),
    ('camino_de_los_molles', 'Camino de Los Molles', 'track', False, [(12100, -4350), (12280, -3800), (12420, -3200), (12600, -1650)]),
    ('camino_de_las_amapolas', 'Camino de las Amapolas', 'track', False, [(12100, -4350), (12000, -5480)]),
    ('camino_de_la_capilla', 'Camino de la Capilla', 'track', False, [(16000, -5500), (15500, -6600)]),
    ('camino_de_la_esperanza', 'Camino de la Esperanza', 'track', False, [(17900, -5650), (18150, -4900), (18300, -3680)]),
]
# The avenue under the raised end of Línea 1, and the streets that leave the scene at its own crossings.
TERMINAL = [(20900, -6560), (21500, -6740), (22150, -6930), (22460, -7050), (22580, -7150), (22600, -7230), (22600, -7275), (22600, -7390), (22600, -7525)]
ROADS.append(('avenida_de_la_terminal', 'Avenida de la Terminal', 'artery', False, [(20900, -6950), (21060, -6700)]+TERMINAL[1:]))
for k, (name, z) in enumerate((('Primera', 3), ('Segunda', 39), ('Tercera', 75), ('Cuarta', 183)), 1):
    ROADS.append((f'calle_{k}', f'Calle {name}', 'street', False, [(OLD_SCENE['x']-217, OLD_SCENE['z']+z), (OLD_SCENE['x']-7, OLD_SCENE['z']+z), (OLD_SCENE['x']+253, OLD_SCENE['z']+z)]))
for k, (name, x) in enumerate((('Primero', 3), ('Segundo', 45), ('Tercero', 141), ('Cuarto', 183)), 1):
    ROADS.append((f'pasaje_{k}', f'Pasaje {name}', 'street', False, [(OLD_SCENE['x']+x, OLD_SCENE['z']-15), (OLD_SCENE['x']+x, OLD_SCENE['z']+110), (OLD_SCENE['x']+x, OLD_SCENE['z']+260)]))
TRAIL = [(22050, -29230), (21200, -29560), (20420, -29510), (19880, -29940), (19880, -30210)]
BRIDGE_NAMES = {('carretera_del_valle', 'rio_de_las_flores'): 'Puente Viejo', ('autopista_exterior', 'rio_de_las_flores'): 'Puente del Norte', ('camino_de_los_molles', 'rio_de_las_flores'): 'Puente de Los Molles'}
# The drive from the centre to Vieja Las Flores: these roads one after another, from the first point to the last.
DRIVES = [('centro_a_vieja', 'De la Plaza de la Constitución a Vieja Las Flores', (-11560, -9340), (22600, -7363), ['avenida_independencia', 'carretera_del_valle'])]
# Streets of houses, drawn by a program where the ground is urban: district, metres between two of them, degrees from north-south.
STREETS = [('city', 260, 0), ('central', 300, 0), ('north', 260, 0), ('northeast', 300, 0), ('industrial', 420, -33), ('port', 330, -24), ('pacific', 230, -22), ('southeast', 340, 0), ('south', 150, 8)]

# ---- The fields of the valley lie in a grid that follows it: origin, degrees from the east to the north, length, and half the width.
FIELDS = dict(origin=(2500, -1900), angle=18, length=27500, half=8200)
# id: name, colour in the picture, share of the fields, and the share near the sea, where the olives grow.
CROPS = dict(maiz=('Maíz', (172, 200, 112), .2, .07), alfalfa=('Alfalfa', (140, 186, 104), .22, .08), cebolla=('Cebolla', (196, 216, 150), .13, .05), oregano=('Orégano', (158, 180, 124), .12, .03), vina=('Viña', (178, 186, 120), .08, .04),
             flores=('Flores', (230, 172, 188), .07, .03), olivos=('Olivos', (150, 164, 122), .03, .58), barbecho=('Barbecho', (198, 172, 138), .15, .12))
OLIVES = 5200  # Metres along the valley where the olive groves thin out.
# The bands of the land from the sea to the tops, after the country around Tacna: name, from and to in metres, ground, what grows there. For scene builders.
ZONES = [
    ('Playa y borde costero', 0, 20, ['beach', 'desert'], ['grama salada', 'totora in wet places']),
    ('Lomas de la costa', 60, 1000, ['scrub', 'desert'], ['herbs and small flowers in the season of fog', 'tillandsia', 'cactus']),
    ('Pampa', 20, 300, ['desert'], ['almost nothing', 'a few small crescent dunes']),
    ('Valle de riego', 2, 60, ['farmland', 'stones'], ['maize', 'alfalfa', 'onion', 'oregano', 'vines', 'olive groves near the sea', 'molle', 'cane along the canals', 'eucalyptus and casuarina as windbreaks']),
    ('Estribaciones', 300, 2000, ['rock', 'desert'], ['bare ribbed slopes', 'a few cactus']),
    ('Laderas de cactus', 2000, 3000, ['scrub', 'rock'], ['column cactus', 'low thorn bushes', 'stone terraces near villages']),
    ('Cumbres', 2450, 3000, ['rock', 'snow'], ['ichu grass', 'thin streaks of snow']),
    ('Bosque del oeste', 0, 1900, ['forest', 'swamp'], ['dense wood, invented: the real country has none'])]

# ---- Metro: id, name, colour, line, stations. A station with a 1 at its end is not in the lore.
TRAIN = dict(town=60, open=110, stop=.5)  # Kilometres per hour between stations, and minutes for each stop.
METRO = [
    ('linea_1_roja', 'Línea 1 Roja', '#d22f2f',
     [(-17200, -14500), (-16600, -14360), (-15600, -13920), (-14700, -13560), (-13900, -13530), (-12800, -13230), (-11800, -12740), (-11300, -12210), (-11300, -10940), (-11300, -9340), (-11130, -8520), (-10700, -7450),
      (-10420, -6740), (-10400, -6430), (-10400, -5680), (-10150, -5330), (-9500, -5200), (-8650, -5120), (-7000, -4600), (-5000, -3650), (-3000, -2980), (-1000, -2480), (300, -2250), (1500, -2050), (2700, -1970), (4800, -1730),
      (6700, -2050), (8500, -2880), (10400, -3130), (12220, -4020), (14220, -4220), (16100, -5170), (18000, -5320), (19600, -6210)]+TERMINAL[:-1]+[(22600, -7550)],
     [('Terminal Norte Las Flores', -17200, -14500), ('Zona Rosa', -14700, -13560), ('Parque de las Montañas', -13900, -13530), ('Naciones Norte', -11300, -10940), ('Centro Financiero', -11300, -9340),
      ('Teatro Nacional', -10850, -7860), ('Mercado Central', -10400, -5810), ('Talleres', -7000, -4600, 1), ('Las Fábricas', -4150, -3350, 1), ('Zona Franca', -420, -2370), ('Mercado Popular', 1500, -2050),
      ('El Descanso', 8500, -2880, 1), ('Los Molles', 12220, -4020, 1), ('Campo Viejo', 20900, -6560, 1), ('Terminal Vieja Las Flores', 22600, -7399)]),
    ('linea_2_azul', 'Línea 2 Azul', '#2457c5',
     [(-13900, -13530), (-13870, -12570), (-13600, -11260), (-12950, -9800), (-12300, -9340), (-11300, -9340), (-9530, -9340), (-8650, -9050), (-8050, -8000), (-7300, -6650), (-6000, -5350), (-4000, -4050), (-3900, -3980),
      (-2700, -3150), (-1900, -2200), (-900, -1250), (300, -700)],
     [('Parque de las Montañas', -13900, -13530), ('Hospital', -12950, -9800), ('Centro Financiero', -11300, -9340), ('Independencia Este', -9530, -9340), ('Fábricas I', -7300, -6650), ('Fábricas II', -6000, -5350),
      ('Fábricas III', -3900, -3980), ('Zona Portuaria', -1900, -2200), ('Muelles', 300, -700)]),
    ('linea_3_verde', 'Línea 3 Verde', '#1d8a4a',
     [(-8980, -10170), (-9540, -10190), (-10300, -9840), (-11300, -9340), (-12000, -9120), (-12850, -8560), (-13500, -7940), (-12600, -7810), (-11200, -7430), (-10050, -7290), (-9540, -7590), (-9000, -7500), (-8480, -6500),
      (-7900, -5000), (-6900, -3600), (-4200, -2240), (-1800, -1300), (-200, -900)],
     [('El Barrio de los Chinos', -8980, -10170), ('Centro Financiero', -11300, -9340), ('Parque de los Pioneros', -13500, -7940), ('Universidad Nacional', -9000, -7500), ('Puerto Oeste', -4200, -2240, 1), ('Puerto', -200, -900)]),
]
RAIL = [('tren_puerto_aeropuerto', 'Tren Puerto - Central - Aeropuerto',
         [(160, -260), (230, -1000), (-500, -2000), (-2500, -2800), (-5400, -4350), (-7500, -6300), (-9150, -8080), (-10200, -9150), (-11120, -9400), (-11000, -10200), (-10000, -11000), (-8500, -10450), (-7000, -8600), (-4800, -6450), (-2300, -5150),
          (170, -5610)],
         [('Estación de Carga del Puerto', 160, -260), ('Estación de Tren Universidad', -9150, -8080), ('Estación de Tren Central', -11120, -9400), ('Estación del Aeropuerto', 170, -5610)])]
FERRY = ('ferry_isla_de_oro', 'Transbordador a la Isla de Oro', [(-15350, -6960), (-15700, -6000), (-16600, -5160), (-17000, -5090)])

# ---- Port and airport.
PIERS = [('muelle_central', 'Muelle Central', (0, -60), (0, 620), 60), ('muelle_oeste', 'Muelle Oeste', (-330, -40), (-330, 560), 46), ('muelle_van_der_meer', 'Muelle Van der Meer', (330, 0), (330, 600), 46)]
BASIN = (-560, 200, 560, 1400, -16)  # Dredged water around the piers: x0, z0, x1, z1, height.
RUNWAY = dict(id='pista', name='Pista 09/27', a=(-1400, -6200), b=(1400, -6200), width=45, height=28)

# ---- Scenes: id, name, place, north-west corner, size, ground, why.
SCENES = [
    ('terminal_vieja_las_flores', 'Terminal Vieja Las Flores', 'old_las_flores', (22507, -7510), (186, 186), 'urban', 'It exists: target/usd_city_stage, with the last stop of Línea 1 over the avenue, the street market and the first hill of houses.'),
    ('mercado_central', 'Mercado Central', 'mercado_central', (-10560, -5990), (320, 300), 'urban', 'A market with a front of glass and steel under Línea 1, and the first street to build with the new kit.'),
    ('centro_financiero', 'Plaza de la Constitución', 'plaza_de_la_constitucion', (-11800, -9890), (800, 620), 'urban', 'The towers, the palace and the square where the three metro lines meet show the new city at its richest.'),
    ('vieja_las_flores', 'Puente Viejo', 'old_las_flores', (22780, -7630), (480, 480), 'urban', 'Adobe houses on both banks of the river are the oldest place of the story and the opposite of the centre.'),
    ('muelles', 'Muelles del puerto', 'puerto_de_las_flores', (-450, -350), (900, 1000), 'ocean', 'Ships, cranes and containers at the end of the central axis, with the sea on three sides.'),
    ('terminal_aerea', 'Terminal del aeropuerto', 'aeropuerto_internacional_de_las_flores', (-450, -6300), (900, 800), 'urban', 'Terminal and runway with the whole wall of the Andes behind them: the first view of every visitor.'),
    ('bahia', 'Paseo de la Bahía de las Olas', 'bahia_de_las_olas', (-15400, -7300), (700, 560), 'beach', 'Surf, food stalls and the coast road around a round bay, for daylight and for a warm night.'),
    ('fabricas', 'Barrio junto a la Electra', 'electra_battery_factory', (-5450, -4510), (600, 520), 'urban', 'Houses against the wall of a battery factory show what the city costs.'),
    ('pantanos', 'Pasarela de los pantanos', 'forest_and_swamps', (-18300, -10340), (500, 500), 'swamp', 'Flooded forest with a boardwalk: the only dense nature scene, and a close horizon is cheap to draw.'),
    ('represa_rio_grande', 'Represa Río Grande', 'rio_grande_dam', (22800, -29910), (1000, 1000), 'rock', 'A wall of concrete between a mountain lake and a fall, with the city far below.'),
    ('san_pedro', 'San Pedro de los Pescadores', 'san_pedro_de_los_pescadores', (31360, -9950), (640, 420), 'desert', 'A thin green line of river and boats in the open desert, where the smugglers pass.'),
    ('valle', 'Campos del Valle Agrícola', 'agricultural_valley', (10600, -3400), (900, 600), 'farmland', 'Irrigated fields and trees on the bank of the wide river, with the Andes to the north.'),
    ('campos', 'Campos y viaducto', 'capilla_del_camino', (14600, -5500), (900, 800), 'farmland', 'The middle of the long drive: the road, the viaduct of Línea 1 beside it, a chapel, and fields to the horizon.'),
    ('parador', 'Parador El Descanso', 'parador_el_descanso', (8250, -3560), (500, 760), 'farmland', 'The stop half way: a diner, trucks and a small station of Línea 1 between the fields.'),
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

# The street kit of a scene in town. A scene in nature or in the fields has none.
KITS = dict(vieja=('terminal_vieja_las_flores', 'vieja_las_flores', 'muelles', 'bahia', 'fabricas', 'san_pedro', 'parador'), nueva=('mercado_central', 'centro_financiero', 'terminal_aerea'))

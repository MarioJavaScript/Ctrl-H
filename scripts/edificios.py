# /// script
# requires-python = ">=3.12,<3.14"
# dependencies = ["numpy", "rasterio", "shapely>=2", "pyproj", "mapbox-vector-tile", "pmtiles"]
# ///
"""Edificios de Hermosillo en 3D: data/raw/mapa/edificios_ms.csv.gz -> data/build/edificios.pmtiles

Contornos: Microsoft Global ML Building Footprints (ODbL), celda 023120210.
Alturas: Google Open Buildings 2.5D Temporal 2023 (CC BY 4.0), leídas por internet; son estimaciones satelitales.
Cada edificio lleva h (metros; falta si no hay medida) y c (colonia: últimos 8 dígitos de cvegeo como número).
Uso, desde la raíz del repo:  uv run scripts/edificios.py
"""
import gzip, json, math, os, urllib.request
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# Lectura por internet con pedazos grandes y sin esperas infinitas. Va en el entorno: rasterio.Env no llega a los hilos
os.environ.update(
    GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", CPL_VSIL_CURL_CHUNK_SIZE="2097152", GDAL_HTTP_TIMEOUT="40",
    GDAL_HTTP_CONNECTTIMEOUT="10", GDAL_HTTP_MAX_RETRY="5", GDAL_HTTP_RETRY_DELAY="1",
)

import mapbox_vector_tile as mvt
import numpy as np
import rasterio
import shapely
from pmtiles.tile import Compression, TileType, zxy_to_tileid
from pmtiles.writer import Writer
from pyproj import Transformer
from rasterio.features import rasterize
from rasterio.windows import from_bounds

CAJA = (-111.13, 28.92, -110.84, 29.24)  # oeste, sur, este, norte
CUBETA = "https://storage.googleapis.com/open-buildings-temporal-data/v1/"
PASO = 2  # metros por pixel al medir alturas
ZOOMS = {11: 500, 12: 220, 13: 80, 14: 0, 15: 0}  # zoom -> área mínima en m²

# Contornos dentro de la caja
geoms = []
with gzip.open("data/raw/mapa/edificios_ms.csv.gz", "rt") as f:
    for linea in f:
        g = json.loads(linea)["geometry"]
        x, y = g["coordinates"][0][0]
        if CAJA[0] <= x <= CAJA[2] and CAJA[1] <= y <= CAJA[3]:
            geoms.append(shapely.Polygon(g["coordinates"][0]))
geoms = np.array(geoms)
a_utm = Transformer.from_crs(4326, 32612, always_xy=True).transform
utm = shapely.transform(geoms, lambda p: np.column_stack(a_utm(p[:, 0], p[:, 1])))
area = shapely.area(utm)
print("edificios:", len(geoms))

# Colonia que contiene el centro de cada edificio
rasgos = json.load(open("data/build/colonias.geojson", encoding="utf-8"))["features"]
arbol = shapely.STRtree([shapely.geometry.shape(r["geometry"]) for r in rasgos])
colonia = np.zeros(len(geoms), int)
edif, pol = arbol.query(shapely.centroid(geoms), predicate="within")
colonia[edif] = [int(rasgos[p]["properties"]["cvegeo"][5:]) for p in pol]
print("dentro de una colonia:", (colonia > 0).sum())

# Teselas de altura que tocan la ciudad
oeste, sur, este, norte = shapely.total_bounds(utm)
fuentes = []
for celda in ("81", "83", "85", "87"):
    man = json.load(urllib.request.urlopen(f"{CUBETA}manifests/{celda}_EPSG_32612_2023_06_30.json"))
    for s in (s for t in man["tilesets"] for s in t["sources"]):
        m, d = s["affineTransform"], s["dimensions"]
        x0, y1 = m["translateX"], m["translateY"]
        x1, y0 = x0 + d["width"] * m["scaleX"], y1 + d["height"] * m["scaleY"]
        if x0 < este and x1 > oeste and y0 < norte and y1 > sur:
            url = man["uriPrefix"].replace("gs://open-buildings-temporal-data/v1/", CUBETA) + s["uris"][0]
            fuentes.append((url, x0, y0, x1, y1))
print("teselas de altura:", len(fuentes))


def medir(fuente):
    """Mediana de la altura dentro de cada edificio que cabe entero en la tesela."""
    url, x0, y0, x1, y1 = fuente
    b = shapely.bounds(utm)
    ids = np.flatnonzero((b[:, 0] >= x0) & (b[:, 1] >= y0) & (b[:, 2] <= x1) & (b[:, 3] <= y1))
    if not len(ids):
        return ids, np.array([])
    c = [math.floor(b[ids, 0].min()), math.floor(b[ids, 1].min()), math.ceil(b[ids, 2].max()), math.ceil(b[ids, 3].max())]
    c = max(c[0], x0), max(c[1], y0), min(c[2], x1), min(c[3], y1)
    ancho, alto = int((c[2] - c[0]) / PASO), int((c[3] - c[1]) / PASO)
    with rasterio.open("/vsicurl/" + url) as r:
        altura = r.read(2, window=from_bounds(*c, r.transform), out_shape=(alto, ancho)).ravel()
    tr = rasterio.transform.from_bounds(*c, ancho, alto)
    marca = rasterize(((g, i + 1) for i, g in enumerate(utm[ids])), (alto, ancho), transform=tr, dtype="int32").ravel()
    ok = (marca > 0) & (altura > 0)
    marca, altura = marca[ok], altura[ok]
    orden = np.lexsort((altura, marca))
    marca, altura = marca[orden], altura[orden]
    quien, ini, n = np.unique(marca, return_index=True, return_counts=True)
    return ids[quien - 1], altura[ini + n // 2]


ALTURAS = Path("data/raw/mapa/alturas.npy")  # medir tarda minutos: se guarda; bórralo para medir de nuevo
if ALTURAS.exists() and len(h := np.load(ALTURAS)) == len(geoms):
    print("alturas ya medidas")
else:
    h = np.zeros(len(geoms))
    with ThreadPoolExecutor(8) as hilos:
        for n, (ids, v) in enumerate(hilos.map(medir, fuentes), 1):
            h[ids] = np.maximum(h[ids], v)
            print(f"tesela de altura {n}/{len(fuentes)}", flush=True)
    np.save(ALTURAS, h)
print("con altura medida:", (h > 0).sum(), "percentiles 5/50/95/99.9:", np.percentile(h[h > 0], [5, 50, 95, 99.9]).round(1))

# Teselas vectoriales: cada edificio va entero en la tesela de su centro, así ninguno se dibuja dos veces
centro = shapely.get_coordinates(shapely.centroid(geoms))
teselas = {}
for z, minimo in ZOOMS.items():
    mundo = 2**z
    fx = lambda lon: (lon + 180) / 360 * mundo
    fy = lambda lat: (1 - np.arcsinh(np.tan(np.radians(lat))) / np.pi) / 2 * mundo
    tx, ty = fx(centro[:, 0]).astype(int), fy(centro[:, 1]).astype(int)
    grupos = defaultdict(list)
    for i in np.flatnonzero(area >= minimo):
        grupos[tx[i], ty[i]].append(i)
    for (x, y), ids in grupos.items():
        rasgos = []
        for i in sorted(ids, key=lambda i: colonia[i]):
            p = shapely.get_coordinates(geoms[i])
            local = np.column_stack(((fx(p[:, 0]) - x) * 4096, (fy(p[:, 1]) - y) * 4096)).round()
            g = shapely.Polygon(local)
            if g.area > 0:
                props = {"c": int(colonia[i])} | ({"h": round(h[i] * 2) / 2} if h[i] > 0 else {})
                rasgos.append({"geometry": g, "properties": props})
        capa = {"name": "edificios", "features": rasgos}
        teselas[zxy_to_tileid(z, int(x), int(y))] = gzip.compress(mvt.encode(capa, default_options={"y_coord_down": True}), 9)

with open("data/build/edificios.pmtiles", "wb") as f:
    w = Writer(f)
    for i in sorted(teselas):
        w.write_tile(i, teselas[i])
    e7 = [int(v * 1e7) for v in CAJA]
    w.finalize(
        {
            "tile_type": TileType.MVT, "tile_compression": Compression.GZIP, "min_zoom": min(ZOOMS), "max_zoom": max(ZOOMS),
            "min_lon_e7": e7[0], "min_lat_e7": e7[1], "max_lon_e7": e7[2], "max_lat_e7": e7[3],
            "center_zoom": 14, "center_lon_e7": (e7[0] + e7[2]) // 2, "center_lat_e7": (e7[1] + e7[3]) // 2,
        },
        {"vector_layers": [{"id": "edificios", "fields": {"c": "Number", "h": "Number"}}]},
    )
tam = [len(t) for t in teselas.values()]
print(f"teselas: {len(tam)}, total {sum(tam) / 1e6:.1f} MB, la mayor {max(tam) / 1e3:.0f} KB")

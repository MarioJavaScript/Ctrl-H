# /// script
# requires-python = ">=3.12,<3.14"
# dependencies = ["numpy", "pillow", "pmtiles"]
# ///
"""Relieve de Hermosillo para el mapa 3D: teselas Terrarium -> data/build/relieve.pmtiles

Fuente: Terrain Tiles en AWS (Mapzen), hecho con SRTM y otras fuentes públicas; crédito en la página.
Se redondea a medio metro para que pese menos: el dato original no es más preciso que eso.
Uso, desde la raíz del repo:  uv run scripts/relieve.py
"""
import io, math, urllib.request
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image
from pmtiles.tile import Compression, TileType, zxy_to_tileid
from pmtiles.writer import Writer

CAJA = (-112.25, 28.55, -110.4, 29.55)
ZOOMS = range(5, 13)


def tesela(lon, lat, z):
    n = 2**z
    return int((lon + 180) / 360 * n), int((1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n)


def baja(zxy):
    url = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{}/{}/{}.png".format(*zxy)
    img = np.array(Image.open(io.BytesIO(urllib.request.urlopen(url, timeout=30).read())).convert("RGB"))
    img[..., 2] &= 0x80
    sale = io.BytesIO()
    Image.fromarray(img).save(sale, "WEBP", lossless=True, quality=100, exact=True)
    return zxy_to_tileid(*zxy), sale.getvalue()


lista = []
for z in ZOOMS:
    (x0, y0), (x1, y1) = tesela(CAJA[0], CAJA[3], z), tesela(CAJA[2], CAJA[1], z)
    lista += [(z, x, y) for x in range(x0, x1 + 1) for y in range(y0, y1 + 1)]
with ThreadPoolExecutor(8) as hilos:
    teselas = sorted(hilos.map(baja, lista))

with open("data/build/relieve.pmtiles", "wb") as f:
    w = Writer(f)
    for i, datos in teselas:
        w.write_tile(i, datos)
    e7 = [int(v * 1e7) for v in CAJA]
    w.finalize(
        {
            "tile_type": TileType.WEBP, "tile_compression": Compression.NONE, "min_zoom": ZOOMS[0], "max_zoom": ZOOMS[-1],
            "min_lon_e7": e7[0], "min_lat_e7": e7[1], "max_lon_e7": e7[2], "max_lat_e7": e7[3],
            "center_zoom": 11, "center_lon_e7": (e7[0] + e7[2]) // 2, "center_lat_e7": (e7[1] + e7[3]) // 2,
        },
        {},
    )
print(f"teselas: {len(teselas)}, {sum(len(d) for _, d in teselas) / 1e6:.1f} MB")

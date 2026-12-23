# /// script
# requires-python = ">=3.12,<3.14"
# dependencies = ["numpy", "shapely>=2", "pyogrio", "pmtiles", "pillow"]
# ///
"""Arroyos de Hermosillo: data/raw/hidro/*_s.zip -> data/build/arroyos.geojson

Fuente: INEGI, Red Hidrográfica escala 1:50 000 edición 2.0, cuencas R. Sonora (702825006843) y R. Bacoachi
(702825006844), de https://www.inegi.org.mx/temas/hidrografia/

Sentido del agua: el documento técnico de INEGI (apartado 7.5, "Direcciones de flujo") dice que "la dirección de
flujo corresponde geométricamente al sentido del trazo de la línea" cuando FLOWDIR = 1. Solo se usan esas líneas,
sin invertir ninguna. Además se compara con el relieve (corre antes scripts/relieve.py) y se detiene si no cuadra.

Cada línea lleva: o = orden de Strahler (1 a 7) y t = "arroyo", "canal" o "central" (línea central de un cuerpo de agua).
Uso, desde la raíz del repo:  uv run scripts/arroyos.py
"""
import glob, io, json, math, zipfile

import numpy as np
import pyogrio
import shapely
from PIL import Image
from pmtiles.reader import MmapSource, Reader

CAJA = (-111.16, 28.90, -110.80, 29.26)
TIPOS = {101: "arroyo", 102: "canal", 103: "central"}
Z = 12

relieve = Reader(MmapSource(open("data/build/relieve.pmtiles", "rb")))
imagenes = {}


def altura(lon, lat):
    n = 2**Z
    x, y = (lon + 180) / 360 * n, (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n
    t = int(x), int(y)
    if t not in imagenes:
        imagenes[t] = np.array(Image.open(io.BytesIO(relieve.get(Z, *t))).convert("RGB")).astype(float)
    r, g, b = imagenes[t][int((y - t[1]) * 256), int((x - t[0]) * 256)]
    return r * 256 + g + b / 256 - 32768


caja = shapely.box(*CAJA)
rasgos, baja, sube, sin_sentido = [], 0, 0, 0
for zip_ in sorted(glob.glob("data/raw/hidro/*_s.zip")):
    for nombre in sorted(n for n in zipfile.ZipFile(zip_).namelist() if n.endswith("_hl.shp")):
        meta, _, geom, campos = pyogrio.raw.read(f"/vsizip/{zip_}/{nombre}", bbox=CAJA)
        if geom is None or not len(geom):
            continue
        d = dict(zip(meta["fields"], campos))
        for g, flujo, orden, tipo in zip(shapely.from_wkb(geom), d["FLOWDIR"], d["ORDER_1"], d["TIPO"]):
            if flujo != 1:
                sin_sentido += 1
                continue
            for linea in shapely.get_parts(g):
                (x0, y0), (x1, y1) = shapely.get_coordinates(linea)[[0, -1]]
                desnivel = altura(x0, y0) - altura(x1, y1)
                baja, sube = baja + (desnivel >= 2), sube + (desnivel <= -2)
                # Recortar y simplificar conservan el sentido del trazo
                for parte in shapely.get_parts(shapely.intersection(linea, caja)):
                    parte = shapely.simplify(parte, 0.00004)
                    if parte.geom_type == "LineString" and not parte.is_empty:
                        rasgos.append({
                            "type": "Feature",
                            "properties": {"o": max(int(orden), 1), "t": TIPOS[int(tipo)]},
                            "geometry": {"type": "LineString", "coordinates": shapely.get_coordinates(parte).round(5).tolist()},
                        })

print(f"líneas: {len(rasgos)}; sin sentido determinado (no se usan): {sin_sentido}")
print(f"con desnivel de 2 m o más: {baja} bajan y {sube} suben según el relieve ({baja / (baja + sube):.0%} de acuerdo)")
if baja < 9 * sube:
    raise SystemExit("el sentido de las líneas no cuadra con el relieve: no se escribe nada")
with open("data/build/arroyos.geojson", "w", encoding="utf-8") as f:
    json.dump({"type": "FeatureCollection", "features": rasgos}, f, separators=(",", ":"))

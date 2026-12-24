# /// script
# requires-python = ">=3.12,<3.14"
# dependencies = ["numpy", "pillow"]
# ///
"""Temperatura de la superficie de noche en Hermosillo -> data/build/calor.png y data/build/calor.json

Fuente: NASA GIBS, MODIS Terra MOD11A2 (compuesto de 8 días, celdas de ~1 km). GIBS publica imágenes en las que
cada color es un intervalo de temperatura de su paleta oficial: aquí se lee el color y se vuelve a grados.
De los compuestos de junio a agosto de ANIO se usa el que tiene más celdas con dato (menos nubes) en la caja;
si empatan, el más reciente. Las celdas sin dato quedan transparentes: no se rellenan.
Uso, desde la raíz del repo:  uv run scripts/calor.py
"""
import io, json, math, re, urllib.error, urllib.request
from datetime import date, timedelta

import numpy as np
from PIL import Image

ANIO = 2025
CAJA = (-111.45, 28.75, -110.55, 29.45)  # oeste, sur, este, norte
Z = 7
CAPA = "MODIS_Terra_L3_Land_Surface_Temp_8Day_Night"
RAIZ = "https://gibs.earthdata.nasa.gov"
# De noche fresca (oscuro) a noche caliente (claro)
RAMPA = ["#3b2a6b", "#7a3b8f", "#c14a78", "#ee7b51", "#f9c35c", "#fdf0a8"]


def baja(url):
    return urllib.request.urlopen(url, timeout=40).read()


# Paleta oficial: color -> °C (centro del intervalo)
paleta = {}
for entrada in re.findall(r"<ColorMapEntry[^>]*>", baja(f"{RAIZ}/colormaps/v1.3/MODIS_Land_Surface_Temp.xml").decode()):
    rgb = re.search(r'rgb="(\d+),(\d+),(\d+)"', entrada)
    k = re.search(r'value="\[([\d.]+),([\d.]+)\)"', entrada)
    if rgb and k:
        paleta[tuple(map(int, rgb.groups()))] = (float(k[1]) + float(k[2])) / 2 - 273.15

n = 2**Z * 256  # celdas de todo el mundo por lado
col = lambda lon: (lon + 180) / 360 * n
fila = lambda lat: (1 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2 * n
lon = lambda c: c / n * 360 - 180
lat = lambda f: math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * f / n))))
c0, c1, f0, f1 = int(col(CAJA[0])), int(col(CAJA[2])) + 1, int(fila(CAJA[3])), int(fila(CAJA[1])) + 1


def grados(fecha):
    """°C de cada celda de la caja en el compuesto que empieza en `fecha`; NaN sin dato."""
    todo = np.full((f1 - f0, c1 - c0), np.nan)
    for tx in range(c0 // 256, (c1 - 1) // 256 + 1):
        for ty in range(f0 // 256, (f1 - 1) // 256 + 1):
            url = f"{RAIZ}/wmts/epsg3857/best/{CAPA}/default/{fecha}/GoogleMapsCompatible_Level{Z}/{Z}/{ty}/{tx}.png"
            px = np.array(Image.open(io.BytesIO(baja(url))).convert("RGBA"))
            for f in range(max(f0, ty * 256), min(f1, ty * 256 + 256)):
                for c in range(max(c0, tx * 256), min(c1, tx * 256 + 256)):
                    r, g, b, a = map(int, px[f - ty * 256, c - tx * 256])
                    if a:
                        todo[f - f0, c - c0] = paleta.get((r, g, b), np.nan)
    return todo


# Los compuestos empiezan los días 1, 9, 17… del año
compuestos = []
for d in range(0, 366, 8):
    inicio = date(ANIO, 1, 1) + timedelta(d)
    if inicio.year == ANIO and inicio.month in (6, 7, 8):
        try:
            t = grados(inicio)
        except urllib.error.HTTPError as e:
            print(inicio, "no disponible:", e.code)
            continue
        compuestos.append((int(np.isfinite(t).sum()), inicio, t))
        print(inicio, f"{compuestos[-1][0]} de {t.size} celdas con dato")
con_dato, inicio, t = max(compuestos, key=lambda x: x[:2])
if con_dato < t.size / 2:
    raise SystemExit("ningún compuesto cubre la mitad de la zona: no se escribe nada")

# Escala entre los percentiles 2 y 98, a grados enteros: unas pocas celdas extremas no aplanan el resto
vale = np.isfinite(t)
minimo, maximo = math.floor(np.percentile(t[vale], 2)), math.ceil(np.percentile(t[vale], 98))
paradas = np.array([[int(h[i : i + 2], 16) for i in (1, 3, 5)] for h in RAMPA], float)
x = np.clip((np.where(vale, t, minimo) - minimo) / (maximo - minimo), 0, 1) * (len(RAMPA) - 1)
img = np.zeros((*t.shape, 4), np.uint8)
for k in range(3):
    img[..., k] = np.interp(x, range(len(RAMPA)), paradas[:, k]).round()
img[..., 3] = vale * 255
Image.fromarray(img).save("data/build/calor.png", optimize=True)

o, e, no, s = lon(c0), lon(c1), lat(f0), lat(f1)
json.dump(
    {
        "inicio": str(inicio), "fin": str(min(inicio + timedelta(7), date(ANIO, 12, 31))),
        "esquinas": [[o, no], [e, no], [e, s], [o, s]], "minimo": minimo, "maximo": maximo, "colores": RAMPA,
        "celdas": int(t.size), "con_dato": con_dato,
    },
    open("data/build/calor.json", "w"),
)
np.save("data/raw/mapa/calor.npy", t)
print(f"{inicio}: {con_dato} de {t.size} celdas, {np.nanmin(t):.1f} a {np.nanmax(t):.1f} °C, escala {minimo} a {maximo} °C")

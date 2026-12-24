# Ctrl-H

Mapa 3D de Hermosillo con las llamadas al 911 de 2018 a 2025. Eliges una tormenta, mueves la línea del tiempo y ves qué colonias se prenden, hora por hora.

Son llamadas al 911, no hechos confirmados.

## Correr

Necesitas Rust, Node y [uv](https://docs.astral.sh/uv/). Todo se corre desde la raíz del repo.

1. **Datos originales** en `data/raw/` (no van en git):

   | Archivo | De dónde |
   |---|---|
   | `213.xlsx` | Hugging Face, `Marcelinux/llamadas911_colonias_hermosillo_2018_2025` |
   | `dcah/` | INEGI, DCAH 2025 (Sonora) |
   | `lluvia.json`, `aeropuerto.csv` | direcciones exactas al inicio de `src/lluvia.rs` |
   | `hidro/702825006843_s.zip`, `hidro/702825006844_s.zip` | INEGI, Red Hidrográfica 1:50 000 edición 2.0, cuencas R. Sonora y R. Bacoachi |
   | `mapa/edificios_ms.csv.gz` | Microsoft Global ML Building Footprints, México, celda `023120210` |

2. **Datos del mapa** en `data/build/`:

   ```
   # colonias.geojson: el comando de mapshaper está al inicio de src/bin/etl.rs
   pmtiles extract https://build.protomaps.com/AAAAMMDD.pmtiles data/build/mapa.pmtiles --bbox=-112.10,28.72,-110.65,29.32 --maxzoom=15
   uv run scripts/relieve.py
   uv run scripts/arroyos.py
   uv run scripts/edificios.py
   uv run scripts/calor.py
   ```

3. **Llamadas y lluvia:** `cargo run --release --bin etl`
4. **Página:** `cd web`, `npm ci`, `npm run build`
5. **Servidor:** `cargo run --release --bin api` y abre http://localhost:3000. El puerto se cambia con `PORT`.

Para desarrollar la página, deja el servidor corriendo y usa `npm run dev` en `web/`.

## Publicar

Un solo programa sirve la página y los datos. Con `data/build/` ya generado:

```
docker build -t ctrl-h .
docker run -p 3000:3000 ctrl-h
```

## Tiempos

Medidos el 23 de diciembre de 2026 en una computadora con Windows 11 y una AMD RX 580.

| Qué | Resultado |
|---|---|
| Consultas del servidor (mediana de 5) | 1 a 17 ms |
| Memoria del servidor | 28 MB |
| Reproducir 2022-07-16 en 1440×900 | 169 cuadros por segundo |
| Celular emulado (390×844, CPU 4 veces más lenta), reproducir | 124 cuadros por segundo |
| Celular emulado, girar el mapa | 42 cuadros por segundo |
| Celular emulado con 4G de 9 Mbps: cifras / mapa | 2.3 s / 3.9 s |
| Celular emulado con 4G de 1.6 Mbps: cifras / mapa | 2.9 s / 5.9 s |

El celular es emulado sobre la tarjeta gráfica de la computadora. Falta medir en un celular real.

## Pruebas

`cargo test` compara contra los números de control de `PLAN.md` (necesita `data/raw/` y `data/build/`). En `web/`: `npm run check` y `npm test`.

## Privacidad

Violencia, urgencias médicas y salud mental por colonia solo salen por mes completo, y nunca con 1 a 4 llamadas. La regla se aplica en el servidor (`src/consultas.rs`).

## Antes de publicar o vender

- El Excel del 911 lo subió un usuario a Hugging Face sin documentación: falta confirmar su origen.
- Open-Meteo: la consulta gratuita no cubre sitios con anuncios o suscripción.
- Foto aérea de Esri: falta confirmar con Esri si permite uso comercial.
- Los créditos y licencias de cada fuente están en `/metodo.html`.

# Ctrl-H: plan de proyecto

Nombre visible: **Ctrl-H**. Repo y paquete de Rust: `ctrl-h` (en el código, `ctrl_h`).

Mapa de Hermosillo hecho con datos públicos que ya existen. Sin reportes de usuarios y sin datos inventados.

**Primera versión:** "Qué le pasa a Hermosillo cuando llueve". Eliges una tormenta, mueves la línea del tiempo y ves qué colonias se prenden, hora por hora.

## Reglas para Claude Code

- No crear ramas, commits ni push. Solo modificar archivos. Al final, listar los archivos tocados y los comandos de git para que Mario los corra.
- Una fase a la vez. No adelantar trabajo de la siguiente.
- Código limpio y corto: si se puede con menos líneas y sigue claro, se hace así.
- Nunca inventar datos. Si falta un archivo o un número no cuadra, detenerse y decirlo.
- Sin emojis en la interfaz: iconos dibujados en SVG.
- `data/raw/` nunca se sube a git.

## Stack

| Parte | Tecnología | Por qué |
|---|---|---|
| Limpieza de datos | Rust (`calamine`, `csv`, `serde`) | Lee el Excel y genera un archivo binario compacto |
| Servidor | Rust (`axum`, `tokio`) | Carga todo en memoria: 2.3 M de filas x 8 bytes = unos 18 MB |
| Base de datos | Ninguna | Los datos no cambian en vivo; recorrer 18 MB en memoria es suficiente |
| Mapa | MapLibre GL JS | Dibuja colonias y flechas con la tarjeta gráfica |
| Interfaz | Svelte + TypeScript + Vite | Menos código que otras opciones |
| Gráficas | uPlot | Ligera y pensada para series de tiempo |

El mapa va en TypeScript y no en Rust: MapLibre es una librería de JavaScript, y pasar la interfaz a Rust agregaría trabajo sin mejorar lo que se ve.

Instalar dependencias con `cargo add` y `npm install` para tomar versiones actuales.

## Estructura

```
ctrl-h/
  PLAN.md
  Cargo.toml
  src/
    lib.rs          modelo, normalización, lectura y escritura del binario
    bin/etl.rs      Excel a data/build/
    bin/api.rs      servidor
  data/
    raw/            originales, fuera de git
    ref/            tablas revisadas a mano: colonias.csv, tipos.csv
    build/          generado, fuera de git
  web/              interfaz
```

## Fuentes

| Dato | Fuente | Archivo |
|---|---|---|
| Llamadas al 911 | Hugging Face, Marcelinux/llamadas911_colonias_hermosillo_2018_2025 (CC BY 4.0) | `data/raw/213.xlsx` |
| Límites de colonias | INEGI, Delimitación de Colonias y otros Asentamientos Humanos (DCAH) 2025 | `data/raw/dcah/` |
| Lluvia por hora | Open-Meteo, API de historial | `data/raw/lluvia.json` |
| Arroyos | INEGI, Red Hidrográfica 1:50 000 | `data/raw/hidro/` |

Pendientes antes de publicar o vender:
- Confirmar el origen del Excel del 911. Lo subió un usuario y no trae documentación.
- Revisar los términos de Open-Meteo y del proveedor de la foto aérea para uso comercial.
- Mostrar el crédito de cada fuente en la página.

## Lo que ya sabemos del Excel

Una hoja por año, 4 columnas: COLONIA, TIPO DE INCIDENTE, FECHA, HORA.

**Números de control.** El ETL debe dar exactamente esto:

| Revisión | Valor |
|---|---|
| Filas válidas (sin encabezados ni las 7 filas vacías de 2024) | 2,297,074 |
| 2018 / 2019 / 2020 / 2021 | 349,131 / 321,326 / 298,725 / 280,185 |
| 2022 / 2023 / 2024 / 2025 | 310,077 / 278,226 / 269,571 / 189,833 |
| Fechas | 2018-01-01 a 2025-09-30 |
| Nombres de colonia normalizados | 2,224 |
| Tipos normalizados | 474 |
| Llamadas de tormenta el 2022-07-16 | 136 |

**Normalización:** NFKD, quitar todo lo que no sea ASCII, mayúsculas, juntar espacios repetidos y recortar.

**Tormenta** es la suma de cuatro tipos: `ARBOL CAIDO O POR CAER`, `CABLES COLGANDO`, `FALLAS DE SEMAFORO`, `INUNDACIONES`.

**Trampas:**
- Las colonias cambian de nombre. CENTRO baja de 12,241 (2022) a 700 (2024) y HERMOSILLO CENTRO sube de 1 a 9,809.
- 236 nombres cubren el 80% de las llamadas; 529 cubren el 95%.
- En septiembre de 2025 cambió el catálogo y aparecen 230 tipos nuevos. Para comparar años se usa hasta agosto de 2025.
- 36,401 llamadas dicen SIN COLONIA: cuentan en el total, no en el mapa.
- 3% son filas idénticas. No borrarlas: pueden ser varias llamadas por lo mismo. Solo reportar cuántas son.
- Son llamadas, no hechos confirmados. La página debe decirlo.

## Privacidad

Violencia, urgencias médicas y salud mental no se muestran por día ni por hora en una colonia: solo por mes, y como "menos de 5" cuando sean pocas. Una fecha y hora exactas en una colonia chica pueden señalar a una familia. La regla se aplica en el servidor, no en la interfaz.

---

## Fase 1. Limpieza (ETL)

**Hacer**
1. Crear el proyecto de Rust, `.gitignore` (`target/`, `data/raw/`, `data/build/`, `node_modules/`, `dist/`) y las carpetas.
2. `etl` lee las 8 hojas de `data/raw/213.xlsx`, normaliza y valida. La hora viene a veces como texto ("07") y a veces como número.
3. Escribir `data/build/llamadas.bin`, ordenado por fecha y hora. Registro de 8 bytes: día desde 2018-01-01 (u16), hora (u8), categoría (u8), tipo (u16), colonia (u16).
4. Escribir `data/build/catalogo.json` con nombres de colonias, tipos y categorías.
5. Generar `data/ref/tipos.csv` (`tipo,categoria,total`) con una primera propuesta. Categorías: tormenta, transito, incendio, medica, ruido, violencia, robo, orden, otros. Si el archivo ya existe, respetarlo.

**Listo cuando:** `cargo test` compara contra todos los números de control y pasa.

## Fase 2. Unir nombres con el mapa

**Antes (Mario):** bajar la DCAH 2025 del sitio de INEGI y ponerla en `data/raw/dcah/`.

**Hacer**
1. Convertir a GeoJSON con `mapshaper`: solo Hermosillo (entidad 26, municipio 030), proyección WGS84, geometría simplificada. Confirmar los nombres de las columnas y la codificación antes de filtrar.
2. Generar `data/ref/colonias.csv`: `nombre_911,total,cve_asen,nombre_inegi,confianza,revisado`. Comparar nombres quitando prefijos como FRACCIONAMIENTO o RESIDENCIAL.
3. Marcar como `revisar` todo lo que no sea coincidencia exacta. No unir por parecido sin revisión: "VILLA DE SERIS NORTE" y "VILLA DE SERIS SUR" no son lo mismo.
4. Imprimir los 236 nombres más importantes sin resolver, de mayor a menor.
5. El ETL usa la tabla para unir nombres.

**Listo cuando:** al menos 80% de las llamadas con colonia caen en un polígono y Mario revisó los dudosos.

## Fase 3. Servidor

**Hacer**, con `axum` y el binario en memoria:

| Ruta | Devuelve |
|---|---|
| `GET /api/meta` | Catálogos, rango de fechas, fuentes |
| `GET /api/mapa?desde&hasta&cat` | Total por colonia |
| `GET /api/serie?colonia&cat&desde&hasta&grano=dia\|mes` | Serie para gráficas |
| `GET /api/tormentas` | Los 50 días con más llamadas de tormenta |
| `GET /api/tormenta/{fecha}` | 24 horas x colonia, y cuántas veces por encima de su día normal |

También sirve los archivos de `web/dist`, para tener un solo programa que subir.

**Listo cuando:** `/api/tormenta/2022-07-16` suma 136 contando las llamadas sin colonia en el mapa, las consultas inválidas responden 400, y hay una prueba de la regla de privacidad.

## Fase 4. Mapa y línea del tiempo

**Estilo:** foto aérea de Hermosillo a pantalla completa, paneles de vidrio esmerilado encima, colores tomados del desierto más un acento, pines en forma de píldora, datos compactos (número grande, barras delgadas, anillo). Debe verse bien en celular.

**Hacer**
1. Mapa con las colonias pintadas por intensidad, con leyenda.
2. Selector de tormentas y línea del tiempo de 24 horas con reproducir y pausar.
3. Al tocar una colonia: total de esa tormenta, comparación con su día normal y horas pico.
4. Aviso visible: "Son llamadas al 911, no hechos confirmados".
5. Estados de carga, error y sin datos.

**Listo cuando:** la tormenta del 2022-07-16 se reproduce fluida en computadora y celular.

## Fase 5. Lluvia

**Hacer**
1. Bajar la lluvia por hora de 2018 a 2025 (lat 29.07, lon -110.96, zona America/Hermosillo) y guardarla en `data/raw/lluvia.json`.
2. Gráfica de lluvia contra llamadas, hora por hora, alineada con la línea del tiempo.
3. Mostrar cuánto tardan en subir las llamadas después de empezar la lluvia.

**Ojo:** la lluvia es un solo valor estimado para toda la ciudad, no por colonia. Decirlo en la página. Que suban juntas no prueba que una cause la otra.

## Fase 6. Flechas de arroyos

Líneas de la red hidrográfica con flechas. Confirmar en los metadatos de INEGI que el sentido de la línea sea el del agua; si no lo es, no dibujar flechas.

## Fase 7. Publicar

Un programa de Rust que sirve la página y los datos. Página de fuentes y método. Medir tiempos en un celular real.

## Después de la primera versión

Negocios (DENUE), choques (INEGI), aire (REMAH), calor (SunCity) y ficha completa por colonia con población para comparar por habitante.

/** Estilo del mapa escrito a mano. Las capas son las mismas en ambos modos: solo cambia la pintura. */
import type { ExpressionSpecification, LayerSpecification, SourceSpecification, StyleSpecification } from 'maplibre-gl'
import type { Calor, Colonias } from '../api'
import { CLASES } from '../calculo'
import { capasArroyos, fuenteArroyos } from './arroyos'

export type Modo = 'dia' | 'noche'

export interface Opciones {
  geo: Colonias
  edificios: boolean
  relieve: boolean
  foto: boolean
  /** Sin valor mientras no se hayan pedido; después solo se muestran u ocultan. */
  arroyos?: boolean
  /** Igual que los arroyos. Mientras se ve, nada del mapa dice llamadas. */
  calor?: { esquinas: Calor['esquinas']; visible: boolean }
}

/** Un solo tono por modo, validado como escala ordinal: de día claro a oscuro, de noche al revés. */
export const RAMPA: Record<Modo, string[]> = {
  dia: ['#d68a47', '#c0682a', '#a04b12', '#7b3608', '#512104'],
  noche: ['#7d561f', '#a5711f', '#cc9026', '#f4b032', '#ffd04f'],
}

const PALETAS = {
  dia: {
    fondo: '#e7dabf', ciudad: '#ebe0c8', verde: '#bcbf90', equipamiento: '#e0d0b4', agua: '#8fb0ba',
    calle: '#f8f0dd', avenida: '#fffaec', autopista: '#f6dca8', via: '#bba98d', limite: '#8a6d4f',
    edificio: '#f4ecdb', texto: '#4a382c', halo: '#f6eedb', acento: '#21150f', contracento: '#fffaf0',
    sombra: '#8a6844', luz: '#fff8e8', cielo: '#cfdbe0', horizonte: '#f1dfc0',
  },
  noche: {
    fondo: '#0b1330', ciudad: '#0e1838', verde: '#0f2a3b', equipamiento: '#121d42', agua: '#08224d',
    calle: '#202e58', avenida: '#31447a', autopista: '#4a5c93', via: '#1d2849', limite: '#7d93d6',
    edificio: '#2c3b66', texto: '#c6cfea', halo: '#0b1330', acento: '#ffffff', contracento: '#ff9d2e',
    sombra: '#01040f', luz: '#31478a', cielo: '#050a1e', horizonte: '#1b2b5c',
  },
}

const n: ExpressionSpecification = ['coalesce', ['feature-state', 'n'], 0]

/** Alto del bloque en llamadas; va aparte de `n` para poder animarlo. */
const alto: ExpressionSpecification = ['coalesce', ['feature-state', 'alto'], 0]

/** Metros de bloque por llamada. */
export const METROS = 70
/** De lejos se levantan las colonias; entre estos acercamientos se hunden y quedan los edificios. */
export const HUNDIR = [12.4, 13.4] as const

const porClase = (modo: Modo, sin: string, valor: ExpressionSpecification = n): ExpressionSpecification =>
  ['step', valor, sin, ...CLASES.flatMap((c, i) => [c.desde, RAMPA[modo][i]])] as unknown as ExpressionSpecification

/** `factor` (0 a 1) hace crecer los edificios al aparecer. Sin medida, 3 m. */
export const altura = (factor: number): ExpressionSpecification => ['*', ['coalesce', ['get', 'h'], 3], factor]

const ancho = (z12: number, z18: number): ExpressionSpecification => ['interpolate', ['exponential', 1.6], ['zoom'], 12, z12, 18, z18]

const tipo = (...kinds: string[]): ExpressionSpecification => ['in', ['get', 'kind'], ['literal', kinds]]

export function estilo(modo: Modo, o: Opciones): StyleSpecification {
  const p = PALETAS[modo]
  const origen = location.origin
  const teselas = (archivo: string) => `pmtiles://${origen}/datos/${archivo}.pmtiles`
  const relieve = { type: 'raster-dem', url: teselas('relieve'), encoding: 'terrarium', tileSize: 256, attribution: 'Terrain Tiles/Mapzen, INEGI (relieve)' } as const

  const sources: Record<string, SourceSpecification> = {
    mapa: { type: 'vector', url: teselas('mapa'), attribution: '<a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noreferrer">© OpenStreetMap</a>' },
    colonias: { type: 'geojson', data: o.geo, attribution: 'INEGI (colonias)' },
  }
  if (o.relieve) Object.assign(sources, { sombras: relieve, terreno: { ...relieve } })
  if (o.edificios)
    sources.edificios = {
      type: 'vector', url: teselas('edificios'), promoteId: { edificios: 'c' },
      attribution: 'Microsoft (edificios), Google Open Buildings (alturas)',
    }
  if (o.foto)
    sources.foto = {
      type: 'raster', tileSize: 256, maxzoom: 18, attribution: 'Imágenes: Esri, Vantor, Earthstar Geographics, GIS User Community',
      tiles: ['https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}'],
    }

  if (o.arroyos !== undefined) sources.arroyos = fuenteArroyos

  const calor = !!o.calor?.visible
  if (o.calor) {
    sources.calor = { type: 'image', url: '/datos/calor.png', coordinates: o.calor.esquinas }
    // Las fuentes de imagen no llevan crédito: va en una vacía, que solo cuenta mientras su capa se ve.
    sources['calor-credito'] = { type: 'geojson', data: { type: 'FeatureCollection', features: [] }, attribution: 'NASA GIBS, MODIS Terra MOD11A2' }
  }
  const deCalor = { visibility: calor ? 'visible' : 'none' } as const

  // Con la foto se apagan las capas dibujadas; las colonias quedan semitransparentes.
  const dibujo = { visibility: o.foto ? 'none' : 'visible' } as const
  const base = (id: string, capa: string, color: string, extra: object = {}): LayerSpecification =>
    ({ id, type: 'fill', source: 'mapa', 'source-layer': capa, layout: dibujo, paint: { 'fill-color': color }, ...extra }) as LayerSpecification
  const calle = (id: string, kind: string, color: string, z12: number, z18: number, minzoom = 0): LayerSpecification => ({
    id, type: 'line', source: 'mapa', 'source-layer': 'roads', minzoom, filter: tipo(kind),
    layout: { ...dibujo, 'line-cap': 'round', 'line-join': 'round' },
    paint: { 'line-color': color, 'line-width': ancho(z12, z18) },
  })
  // Lejos mandan los rellenos; cerca, los edificios (si los hay).
  const cerca = o.edificios ? (o.foto ? 0.3 : 0.34) : 0.7
  const lejos = o.foto ? 0.64 : 0.86

  const layers: LayerSpecification[] = [
    { id: 'fondo', type: 'background', paint: { 'background-color': p.fondo } },
    ...(o.foto ? [{ id: 'foto', type: 'raster', source: 'foto', paint: { 'raster-brightness-max': modo === 'noche' ? 0.55 : 1, 'raster-saturation': -0.15 } } as LayerSpecification] : []),
    base('ciudad', 'landuse', p.ciudad, { filter: tipo('residential') }),
    base('equipamiento', 'landuse', p.equipamiento, { filter: tipo('school', 'university', 'college', 'hospital', 'industrial', 'commercial', 'aerodrome', 'kindergarten') }),
    base('verde', 'landuse', p.verde, { filter: tipo('park', 'pitch', 'golf_course', 'grass', 'garden', 'wood', 'nature_reserve', 'recreation_ground', 'zoo', 'playground') }),
    ...(o.relieve
      ? [{
          id: 'sombras', type: 'hillshade', source: 'sombras', layout: dibujo,
          paint: { 'hillshade-exaggeration': 0.45, 'hillshade-shadow-color': p.sombra, 'hillshade-highlight-color': p.luz, 'hillshade-accent-color': p.sombra },
        } as LayerSpecification]
      : []),
    base('agua', 'water', p.agua, { filter: ['==', ['geometry-type'], 'Polygon'] }),
    {
      id: 'rios', type: 'line', source: 'mapa', 'source-layer': 'water', filter: ['==', ['geometry-type'], 'LineString'], layout: dibujo,
      paint: { 'line-color': p.agua, 'line-width': ancho(1, 8) },
    },
    {
      id: 'colonias', type: 'fill', source: 'colonias',
      paint: {
        'fill-color': porClase(modo, 'rgba(0,0,0,0)'),
        'fill-opacity': calor ? 0 : ['interpolate', ['linear'], ['zoom'], 12.5, lejos, 14.5, cerca],
      },
    },
    ...(o.calor
      ? ([
          // Sin suavizar: cada cuadro es una medida de 1 km.
          { id: 'calor', type: 'raster', source: 'calor', layout: deCalor, paint: { 'raster-opacity': o.foto ? 0.62 : 0.7, 'raster-resampling': 'nearest', 'raster-fade-duration': 0 } },
          { id: 'calor-credito', type: 'line', source: 'calor-credito', layout: deCalor },
        ] as LayerSpecification[])
      : []),
    {
      id: 'colonias-orilla', type: 'line', source: 'colonias',
      paint: {
        'line-color': o.foto ? '#ffffff' : p.limite,
        'line-width': ['interpolate', ['linear'], ['zoom'], 11, 0.4, 16, 1.4],
        'line-opacity': calor ? 0.4 : ['case', ['>', n, 0], 0.9, o.foto ? 0.25 : 0.2],
      },
    },
    calle('calles', 'minor_road', p.calle, 0.4, 9, 12),
    calle('avenidas', 'major_road', p.avenida, 1.2, 15),
    calle('autopistas', 'highway', p.autopista, 2, 18),
    calle('tren', 'rail', p.via, 0.6, 3),
    ...(o.arroyos === undefined ? [] : capasArroyos(modo, o.foto, o.arroyos)),
    {
      id: 'elegida-borde', type: 'line', source: 'colonias', filter: ['==', ['id'], -1],
      layout: { 'line-join': 'round' }, paint: { 'line-color': p.contracento, 'line-width': 7 },
    },
    {
      id: 'elegida', type: 'line', source: 'colonias', filter: ['==', ['id'], -1],
      layout: { 'line-join': 'round' }, paint: { 'line-color': p.acento, 'line-width': 3 },
    },
  ]

  // Con el calor los edificios quedan neutros y dejan ver la celda de abajo.
  const colorEdificio = calor ? p.edificio : porClase(modo, p.edificio)
  if (o.edificios) {
    const capa = { source: 'edificios', 'source-layer': 'edificios', minzoom: 11 }
    layers.push(
      { id: 'edificios-plano', type: 'fill', ...capa, minzoom: 12.5, layout: { visibility: 'none' }, paint: { 'fill-color': colorEdificio, 'fill-opacity': calor ? 0.4 : o.foto ? 0.6 : 1, 'fill-outline-color': p.sombra } },
      {
        id: 'edificios', type: 'fill-extrusion', ...capa,
        paint: {
          'fill-extrusion-color': colorEdificio,
          'fill-extrusion-height': altura(1),
          'fill-extrusion-opacity': calor ? 0.45 : o.foto ? 0.6 : 0.94,
          'fill-extrusion-vertical-gradient': true,
        },
      },
    )
  }

  layers.push({
    id: 'bloques', type: 'fill-extrusion', source: 'colonias', maxzoom: HUNDIR[1],
    paint: {
      // Al bajar a cero conserva el color de la altura que le queda.
      'fill-extrusion-color': porClase(modo, p.edificio, ['case', ['>', n, 0], n, ['ceil', alto]]),
      'fill-extrusion-height': ['interpolate', ['linear'], ['zoom'], HUNDIR[0], ['*', alto, METROS], HUNDIR[1], 0],
      'fill-extrusion-opacity': ['case', ['>', alto, 0], o.foto ? 0.62 : 0.93, 0],
      'fill-extrusion-vertical-gradient': true,
    },
  })

  const letras = { 'text-color': p.texto, 'text-halo-color': p.halo, 'text-halo-width': 1.4 }
  layers.push(
    {
      id: 'nombres-calles', type: 'symbol', source: 'mapa', 'source-layer': 'roads', minzoom: 14, filter: tipo('major_road', 'minor_road', 'highway'),
      layout: { 'symbol-placement': 'line', 'text-field': ['get', 'name'], 'text-font': ['Noto Sans Regular'], 'text-size': 11 },
      paint: letras,
    },
    {
      id: 'lugares', type: 'symbol', source: 'mapa', 'source-layer': 'places', minzoom: 11.5, maxzoom: 16, filter: tipo('neighbourhood', 'locality'),
      layout: { 'text-field': ['get', 'name'], 'text-font': ['Noto Sans Medium'], 'text-size': 11.5, 'text-max-width': 7, 'text-padding': 12 },
      paint: letras,
    },
  )

  return {
    version: 8,
    // Sin transiciones: con relieve, MapLibre guarda el dibujo a medio cambiar de color.
    transition: { duration: 0, delay: 0 },
    glyphs: `${origen}/fuentes/{fontstack}/{range}.pbf`,
    sources,
    layers,
    light: { anchor: 'viewport', position: [1.3, 250, 40], color: modo === 'dia' ? '#fff3dc' : '#fff2e0', intensity: modo === 'dia' ? 0.38 : 0.3 },
    sky: { 'sky-color': p.cielo, 'horizon-color': p.horizonte, 'fog-color': p.horizonte, 'sky-horizon-blend': 0.7, 'horizon-fog-blend': 0.6, 'fog-ground-blend': 0.7 },
  }
}

/**
 * Arroyos de INEGI. El sentido en que viene trazada cada línea es el sentido del agua:
 * las coordenadas no se tocan y la flecha sigue el trazo del primer punto al último.
 */
import type { ExpressionSpecification, LayerSpecification, Map as Mapa, SourceSpecification } from 'maplibre-gl'
import type { Modo } from './estilo'

export const fuenteArroyos: SourceSpecification = {
  type: 'geojson',
  data: '/datos/arroyos.geojson',
  attribution: 'INEGI (arroyos, 1:50 000)',
}

const orden: ExpressionSpecification = ['get', 'o']
/** Grosor o tamaño según el orden de Strahler y el acercamiento. */
const porOrden = (base: number, paso: number): ExpressionSpecification => ['+', base, ['*', paso, orden]]
// De lejos solo los cauces grandes.
const cuales: ExpressionSpecification = ['step', ['zoom'], ['>=', orden, 3], 13, true]

const COLORES = {
  dia: { agua: '#0f6fae', orilla: '#f4fbff', flecha: '#08466f' },
  noche: { agua: '#43b7f5', orilla: '#04122b', flecha: '#c4ecff' },
  foto: { agua: '#5fd3ff', orilla: '#052a40', flecha: '#ffffff' },
}

export function capasArroyos(modo: Modo, foto: boolean, visible: boolean): LayerSpecification[] {
  const c = COLORES[foto ? 'foto' : modo]
  const vista = visible ? 'visible' : 'none'
  const linea = (id: string, color: string, extra: number): LayerSpecification => ({
    id, type: 'line', source: 'arroyos', filter: cuales,
    layout: { visibility: vista, 'line-cap': 'round', 'line-join': 'round' },
    paint: {
      'line-color': color,
      'line-width': ['interpolate', ['linear'], ['zoom'],
        10, porOrden(extra, 0.3), 14, porOrden(0.7 + extra, 0.45), 18, porOrden(2 + extra, 1.1)],
    },
  })
  return [
    linea('arroyos-orilla', c.orilla, 1.8),
    linea('arroyos', c.agua, 0),
    {
      id: 'arroyos-flechas', type: 'symbol', source: 'arroyos', filter: cuales, minzoom: 10,
      layout: {
        visibility: vista,
        'symbol-placement': 'line',
        'symbol-spacing': 100,
        'icon-image': 'flecha-agua',
        'icon-rotation-alignment': 'map',
        'icon-pitch-alignment': 'map',
        'icon-size': ['interpolate', ['linear'], ['zoom'], 10, porOrden(0.6, 0.07), 16, porOrden(1, 0.1)],
        'icon-padding': 1,
      },
      paint: { 'icon-color': c.flecha, 'icon-halo-color': c.orilla, 'icon-halo-width': 1.5 },
    },
  ]
}

/** Punta de flecha hacia la derecha (el avance de la línea), como campo de distancias para poder teñirla. */
function punta() {
  const lado = 24
  const vertices = [[5, 4], [21, 12], [5, 20], [9, 12]]
  const data = new Uint8Array(lado * lado * 4)
  for (let y = 0; y < lado; y++)
    for (let x = 0; x < lado; x++) {
      const px = x + 0.5
      const py = y + 0.5
      let distancia = Infinity
      let dentro = false
      for (let i = 0; i < vertices.length; i++) {
        const [ax, ay] = vertices[i]
        const [bx, by] = vertices[(i + 1) % vertices.length]
        const t = Math.max(0, Math.min(1, ((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2)))
        distancia = Math.min(distancia, Math.hypot(px - ax - t * (bx - ax), py - ay - t * (by - ay)))
        if (ay > py !== by > py && px < ax + ((py - ay) / (by - ay)) * (bx - ax)) dentro = !dentro
      }
      // En las imágenes SDF de MapLibre el borde vale 192 y el radio son 8 píxeles.
      data[(y * lado + x) * 4 + 3] = Math.max(0, Math.min(255, 192 + (dentro ? distancia : -distancia) * 32))
    }
  return { width: lado, height: lado, data }
}

export function ponerFlecha(map: Mapa) {
  map.setMissingStyleImageResolver((id) => {
    if (id === 'flecha-agua') map.addImage(id, punta(), { sdf: true, pixelRatio: 2 })
    return Promise.resolve()
  })
}

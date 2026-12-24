/** Formas exactas de src/servidor.rs y src/consultas.rs */
import type { FeatureCollection, MultiPolygon, Polygon } from 'geojson'

export interface Meta {
  colonias: { nombre: string; cvegeo: string | null }[]
  tipos_tormenta: string[]
  aviso: string
  fuentes: { dato: string; fuente: string; licencia: string; url: string }[]
  desde: string
  hasta: string
}

export interface DiaTormenta {
  fecha: string
  total: number
}

export interface Detalle {
  total: number
  normal: number
  veces: number | null
  horas: number[]
  tipos: number[]
}

export interface LluviaDia {
  /** Milímetros estimados por hora (Open-Meteo). */
  mm: number[]
  /** Lluvia reportada en el aeropuerto; null es que no hubo reporte. */
  aeropuerto: (boolean | null)[]
  inicio: string | null
  pico: number
  horas_despues: number | null
}

/** Temperatura de la superficie de noche: la imagen y cómo leerla (/datos/calor.json). */
export interface Calor {
  inicio: string
  fin: string
  esquinas: [[number, number], [number, number], [number, number], [number, number]]
  minimo: number
  maximo: number
  colores: string[]
}

/** Cifra de contexto (/api/contexto): describe a su `lugar`, nunca a una colonia. */
export interface Indicador {
  id: string
  nombre: string
  valor: number
  unidad: string
  anio: number
  nivel: string
  lugar: string
  nota: string
  fuente: string
  url: string
}

export interface LluviaGeneral {
  episodios: number
  seco_antes: number
  desde: string
  hasta: string
  horas: number[]
  veces: number[]
  llamadas: number[]
  usual: number[]
}

export interface Tormenta extends Detalle {
  fecha: string
  lluvia: LluviaDia
  colonias: (Detalle & { id: number })[]
}

export type Colonias = FeatureCollection<Polygon | MultiPolygon, { cvegeo: string; nombre: string; tipo: string }>

export async function pedir<T>(ruta: string, signal?: AbortSignal): Promise<T> {
  const r = await fetch(ruta, { signal }).catch((e: unknown) => {
    if (signal?.aborted) throw e
    throw new Error('No hubo respuesta del servidor.')
  })
  if (!r.ok) {
    const cuerpo = await r.json().catch(() => null)
    throw new Error(cuerpo?.error ?? `El servidor respondió ${r.status} al pedir ${ruta}.`)
  }
  return r.json().catch((e: unknown) => {
    if (signal?.aborted) throw e
    throw new Error(`La respuesta de ${ruta} no se pudo leer.`)
  })
}

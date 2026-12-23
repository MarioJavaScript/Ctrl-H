/** Estado de la aplicación y todo lo que se deriva de él. */
import { pedir, type Colonias, type DiaTormenta, type LluviaGeneral, type Meta, type Tormenta } from './api'
import { centro, contar, distinguir, entero, fechaValida } from './calculo'

const FECHA_INICIAL = '2022-07-16'
const MS_POR_HORA = 900
const url = new URLSearchParams(location.search)

/** Número de colonia: el mismo que usa la capa de edificios. */
export const numero = (cvegeo: string) => Number(cvegeo.slice(5))

export const app = $state({
  fecha: FECHA_INICIAL,
  hora: entero(url.get('h'), 23) ?? 23,
  acumulado: true,
  reproduciendo: false,
  seleccion: null as number | null,
  modo: (document.documentElement.dataset.modo ?? 'dia') as 'dia' | 'noche',
  cargando: true,
  error: '',
})


// Los datos del servidor no se mutan: se reemplazan enteros.
class Actual {
  tormenta = $state.raw<Tormenta | null>(null)
}
class Base {
  meta = $state.raw<Meta | null>(null)
  geo = $state.raw<Colonias | null>(null)
  tormentas = $state.raw<DiaTormenta[]>([])
  lluvia = $state.raw<LluviaGeneral | null>(null)
}
export const actual = new Actual()
export const base = new Base()

let pedido: AbortController | undefined

export async function cargar() {
  app.error = ''
  app.cargando = true
  try {
    if (!base.meta) {
      const [meta, tormentas, geo] = await Promise.all([
        pedir<Meta>('/api/meta'),
        pedir<DiaTormenta[]>('/api/tormentas'),
        pedir<Colonias>('/datos/colonias.geojson'),
      ])
      for (const f of geo.features) f.id = numero(f.properties.cvegeo)
      const t = url.get('t')
      if (fechaValida(t, meta.desde, meta.hasta)) app.fecha = t
      const c = entero(url.get('c'), 1e8)
      if (geo.features.some((f) => f.id === c)) app.seleccion = c
      Object.assign(base, { meta, geo, tormentas })
      // El promedio general no detiene la página si falla.
      pedir<LluviaGeneral>('/api/lluvia').then((l) => (base.lluvia = l)).catch(() => {})
    }
    await elegirTormenta(app.fecha)
  } catch (e) {
    app.error = (e as Error).message
    app.cargando = false
  }
}

export async function elegirTormenta(fecha: string) {
  pedido?.abort()
  pedido = new AbortController()
  const { signal } = pedido
  pausar()
  // Se borra antes de pedir: nada se pinta con datos de la tormenta anterior.
  if (actual.tormenta?.fecha !== fecha) actual.tormenta = null
  Object.assign(app, { fecha, cargando: true, error: '' })
  try {
    const t = await pedir<Tormenta>(`/api/tormenta/${fecha}`, signal)
    if (signal.aborted) return
    actual.tormenta = t
  } catch (e) {
    if (signal.aborted) return
    app.error = (e as Error).message
  }
  app.cargando = false
}

let reloj: ReturnType<typeof setInterval> | undefined

export function pausar() {
  clearInterval(reloj)
  app.reproduciendo = false
}

export function alternar() {
  if (app.reproduciendo) return pausar()
  if (!actual.tormenta) return
  if (app.hora === 23) app.hora = 0
  app.reproduciendo = true
  reloj = setInterval(() => {
    if (app.hora < 23) app.hora++
    if (app.hora === 23) pausar()
  }, MS_POR_HORA)
}

export function cambiarModo() {
  app.modo = app.modo === 'dia' ? 'noche' : 'dia'
  document.documentElement.dataset.modo = app.modo
  try {
    localStorage.modo = app.modo
  } catch {
    // sin almacenamiento el modo solo dura esta visita
  }
}

/** Nombre de INEGI, tipo y, si el nombre se repite, la zona de cada colonia del mapa. */
const nombres = $derived.by(() => {
  const lista = base.geo?.features.map((f) => ({ id: f.id as number, ...f.properties, centro: centro(f.geometry) })) ?? []
  const zonas = distinguir(lista)
  return new Map(lista.map((c) => [c.id, { nombre: c.nombre, tipo: c.tipo, zona: zonas.get(c.id) }]))
})

/** Llamadas de la tormenta actual, por número de colonia. */
const porColonia = $derived.by(() => {
  const m = new Map<number, Tormenta['colonias'][number]>()
  for (const c of actual.tormenta?.colonias ?? []) {
    const cvegeo = base.meta?.colonias[c.id]?.cvegeo
    if (cvegeo) m.set(numero(cvegeo), c)
  }
  return m
})

export const derivado = {
  get nombres() {
    return nombres
  },
  get porColonia() {
    return porColonia
  },
  /** Llamadas sin lugar en el mapa. */
  get sinUbicar() {
    const t = actual.tormenta
    return t ? t.total - [...porColonia.values()].reduce((a, c) => a + c.total, 0) : 0
  },
  /** Cuántas llamadas colorea cada colonia a la hora elegida. */
  conteos(acumulado: boolean) {
    const m = new Map<number, number>()
    for (const [id, c] of porColonia) {
      const n = contar(c.horas, app.hora, acumulado)
      if (n) m.set(id, n)
    }
    return m
  },
}

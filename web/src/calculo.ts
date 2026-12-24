/** Funciones puras: nada de DOM ni de estado. */

const MESES = 'enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre'.split(' ')

export const NOMBRES_TIPO: Record<string, string> = {
  'ARBOL CAIDO O POR CAER': 'Árboles caídos o por caer',
  'CABLES COLGANDO': 'Cables colgando',
  'FALLAS DE SEMAFORO': 'Semáforos con falla',
  INUNDACIONES: 'Inundaciones',
}

/** Escala fija para todas las tormentas; la posición es la clase (1 a 5). */
export const CLASES = [
  { desde: 1, texto: '1' },
  { desde: 2, texto: '2' },
  { desde: 3, texto: '3 a 4' },
  { desde: 5, texto: '5 a 7' },
  { desde: 8, texto: '8 o más' },
]

export const clase = (n: number) => CLASES.filter((c) => n >= c.desde).length

export const llamadas = (n: number) => `${n.toLocaleString('es-MX')} ${n === 1 ? 'llamada' : 'llamadas'}`

/** Llamadas visibles a una hora: las de esa hora o todas desde las 0:00. */
export const contar = (horas: number[], hora: number, acumulado: boolean) =>
  acumulado ? horas.slice(0, hora + 1).reduce((a, b) => a + b, 0) : horas[hora]

export function fechaLarga(fecha: string) {
  const [a, m, d] = fecha.split('-').map(Number)
  return `${d} de ${MESES[m - 1]} de ${a}`
}

/** Del primer al último día, sin repetir el mes ni el año cuando son el mismo. */
export function periodo(inicio: string, fin: string) {
  const a = fechaLarga(inicio)
  const b = fechaLarga(fin)
  if (inicio.slice(0, 7) === fin.slice(0, 7)) return `${Number(inicio.slice(8))} al ${b}`
  return `${inicio.slice(0, 4) === fin.slice(0, 4) ? a.slice(0, a.lastIndexOf(' de ')) : a} al ${b}`
}

/** Número de un indicador tal como lo trae la fuente, escrito a la mexicana. */
export const cifra = (n: number) => n.toLocaleString('es-MX', { maximumFractionDigits: 3 })

export const horaCorta = (h: number) => `${h}:00`
export const rangoHora = (h: number) => `${h}:00 a ${h}:59`

/** Fecha AAAA-MM-DD que existe y cae dentro de [desde, hasta]. */
export function fechaValida(s: string | null, desde: string, hasta: string): s is string {
  if (!s || !/^\d{4}-\d{2}-\d{2}$/.test(s) || s < desde || s > hasta) return false
  const d = new Date(`${s}T00:00:00Z`)
  return !Number.isNaN(d.getTime()) && d.toISOString().startsWith(s)
}

/** Entero escrito tal cual, de 0 a `max`; si no, null. */
export const entero = (s: string | null, max: number) => (s && /^\d+$/.test(s) && Number(s) <= max ? Number(s) : null)

const enLista = (partes: string[]) => (partes.length < 2 ? partes.join('') : `${partes.slice(0, -1).join(', ')} y ${partes.at(-1)}`)

/** Lo normal es el promedio diario del mismo año sin contar el día. `veces` afina el valor redondeado. */
export function textoNormal({ total, normal, veces }: { total: number; normal: number; veces: number | null }) {
  if (veces === null) return 'El único día de ese año con llamadas de tormenta aquí'
  const n = veces > 0 ? total / veces : normal
  if (n >= 1.5) return `Lo normal: ${n.toLocaleString('es-MX', { maximumFractionDigits: 1 })} llamadas al día`
  if (n >= 0.75) return 'Lo normal: cerca de 1 llamada al día'
  const dias = 1 / n
  const paso = dias < 20 ? 1 : dias < 100 ? 5 : 10
  return `Lo normal: 1 llamada cada ${Math.round(dias / paso) * paso} días`
}

/** Con 1 o 2 llamadas se dice la hora; con más, las horas con más llamadas. */
export function textoHoras(horas: number[]) {
  const total = contar(horas, 23, true)
  if (!total) return ''
  const max = Math.max(...horas)
  const cuales = (minimo: number) => horas.flatMap((n, h) => (n >= minimo ? [horaCorta(h)] : []))
  if (total <= 2) return `${total === 1 ? 'Fue' : 'Fueron'} a las ${enLista(cuales(1))}`
  const pico = cuales(max)
  if (pico.length > 3) return `Sin una hora pico: ${pico.length} horas con ${llamadas(max)} cada una`
  return `${pico.length === 1 ? 'Hora pico' : 'Horas pico'}: ${enLista(pico)} (${llamadas(max)}${pico.length > 1 ? ' cada una' : ''})`
}

export const sinAcentos = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

/** Plaza Zaragoza, para decir hacia dónde queda cada colonia. */
const CENTRO: [number, number] = [-110.9553, 29.0756]
const RUMBOS = ['oriente', 'nororiente', 'norte', 'norponiente', 'poniente', 'surponiente', 'sur', 'suroriente']

export function zona([lng, lat]: [number, number]) {
  if (lng < -111.75) return 'Bahía de Kino'
  if (lng < -111.3) return 'Poblado Miguel Alemán'
  const x = (lng - CENTRO[0]) * 97.3 // km por grado a esta latitud
  const y = (lat - CENTRO[1]) * 110.8
  if (Math.hypot(x, y) < 1.5) return 'centro'
  return RUMBOS[(Math.round(Math.atan2(y, x) / (Math.PI / 4)) + 8) % 8]
}

/** Para los nombres repetidos: la zona y, si aun así empatan, un número. */
export function distinguir(lista: { id: number; nombre: string; centro: [number, number] }[]) {
  const grupos = (clave: (c: (typeof lista)[number]) => string, de: typeof lista) => Object.values(Object.groupBy(de, clave)) as (typeof lista)[]
  const marcas = new Map<number, string>()
  for (const repetidas of grupos((c) => sinAcentos(c.nombre), lista)) {
    if (repetidas.length < 2) continue
    for (const enZona of grupos((c) => zona(c.centro), repetidas))
      enZona.forEach((c, i) => marcas.set(c.id, zona(c.centro) + (enZona.length > 1 ? ` ${i + 1}` : '')))
  }
  return marcas
}

/** Punto para la etiqueta de un polígono: centroide de su anillo exterior más grande. */
export function centro(g: { type: string; coordinates: unknown }): [number, number] {
  const anillos = (g.type === 'Polygon' ? [g.coordinates] : g.coordinates) as number[][][][]
  let mejor: [number, number] = [0, 0]
  let mayor = -1
  for (const [anillo] of anillos) {
    let area = 0
    let x = 0
    let y = 0
    const [x0, y0] = anillo[0]
    for (let i = 1; i < anillo.length; i++) {
      const ax = anillo[i - 1][0] - x0
      const ay = anillo[i - 1][1] - y0
      const bx = anillo[i][0] - x0
      const by = anillo[i][1] - y0
      const c = ax * by - bx * ay
      area += c
      x += (ax + bx) * c
      y += (ay + by) * c
    }
    if (Math.abs(area) > mayor) {
      mayor = Math.abs(area)
      mejor = area ? [x0 + x / (3 * area), y0 + y / (3 * area)] : [x0, y0]
    }
  }
  return mejor
}

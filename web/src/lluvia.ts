/** Frases sobre la lluvia. Todo número sale de la respuesta del servidor. */
import type { LluviaDia, LluviaGeneral } from './api'

export const AVISOS = [
  'La lluvia es un solo valor estimado para toda la ciudad, no por colonia.',
  'Que suban juntas no prueba que una cause la otra.',
]
export const AVISO_ESTIMACION =
  'La estimación de Open-Meteo a veces falla la hora o no ve tormentas locales; por eso se muestran también los reportes del aeropuerto.'

export const mm = (n: number) => `${n.toLocaleString('es-MX')} mm`

/** Lo que se sabe del aeropuerto en una hora: null es que no hubo reporte, no que no lloviera. */
export const reporte = (r: boolean | null) =>
  r === null ? 'sin reporte del aeropuerto' : r ? 'el aeropuerto reportó lluvia' : 'el aeropuerto no reportó lluvia'

const horasDespues = (n: number) => (n === 0 ? 'en la misma hora' : n === 1 ? 'una hora después' : `${n} horas después`)

export function fraseTormenta({ inicio, horas_despues }: LluviaDia, fecha: string) {
  if (inicio === null || horas_despues === null)
    return 'El aeropuerto no reportó lluvia en las horas previas al pico. Es una sola estación: pudo llover en otra zona.'
  const [dia, hora] = inicio.split('T')
  const antes = dia < fecha ? ' del día anterior' : ''
  return `El aeropuerto reportó lluvia desde las ${Number(hora.slice(0, 2))}:00${antes}; el pico de llamadas llegó ${horasDespues(horas_despues)}.`
}

const MESES = ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto', 'septiembre', 'octubre', 'noviembre', 'diciembre']

export function fraseGeneral(g: LluviaGeneral) {
  const x = (n: number) => `${n.toLocaleString('es-MX')} veces`
  const alInicio = g.veces[g.horas.indexOf(0)]
  const maximo = Math.max(...g.veces)
  const cuando = g.horas[g.veces.indexOf(maximo)]
  const tope = cuando === 0 ? 'y ese es su máximo' : `y llegan al máximo ${horasDespues(cuando)} (${x(maximo)})`
  const [anio, mes] = g.hasta.split('-').map(Number)
  return (
    `Cuando empieza a llover, las llamadas suben a ${x(alInicio)} lo usual en esa misma hora ${tope}. ` +
    `Promedio de ${g.episodios} inicios de lluvia, ${g.desde.slice(0, 4)} a ${MESES[mes - 1]} de ${anio}.`
  )
}

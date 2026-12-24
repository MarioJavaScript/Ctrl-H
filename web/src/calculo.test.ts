import assert from 'node:assert/strict'
import test from 'node:test'
import { centro, clase, contar, distinguir, zona, entero, fechaLarga, fechaValida, rangoHora, sinAcentos, textoHoras, textoNormal } from './calculo.ts'
import { cifra, periodo } from './calculo.ts'

const horas = (...pares: [number, number][]) => {
  const h = Array<number>(24).fill(0)
  for (const [hora, n] of pares) h[hora] = n
  return h
}

test('acumular o solo la hora', () => {
  const h = horas([1, 2], [3, 5], [23, 1])
  assert.equal(contar(h, 0, true), 0)
  assert.equal(contar(h, 3, true), 7)
  assert.equal(contar(h, 3, false), 5)
  assert.equal(contar(h, 23, true), 8)
})

test('escala fija', () => {
  assert.deepEqual([0, 1, 2, 3, 4, 5, 7, 8, 11].map(clase), [0, 1, 2, 3, 3, 4, 4, 5, 5])
})

test('fechas', () => {
  assert.equal(fechaLarga('2022-07-16'), '16 de julio de 2022')
  assert.equal(rangoHora(14), '14:00 a 14:59')
  const ok = (s: string | null) => fechaValida(s, '2018-01-01', '2025-09-30')
  assert.ok(ok('2024-02-29'))
  for (const s of [null, '', '2023-02-29', '2017-12-31', '2025-10-01', '16-07-2022', '2022-13-01']) assert.ok(!ok(s))
  assert.equal(entero('14', 23), 14)
  for (const s of [null, '24', '-1', '1.5', 'x']) assert.equal(entero(s, 23), null)
})

test('lo normal se dice sin decimales raros', () => {
  assert.equal(textoNormal({ total: 3, normal: 0.03, veces: 90 }), 'Lo normal: 1 llamada cada 30 días')
  assert.equal(textoNormal({ total: 4, normal: 0.01, veces: 291.2 }), 'Lo normal: 1 llamada cada 75 días')
  assert.equal(textoNormal({ total: 136, normal: 9.71, veces: 14 }), 'Lo normal: 9.7 llamadas al día')
  assert.equal(textoNormal({ total: 2, normal: 0, veces: null }), 'El único día de ese año con llamadas de tormenta aquí')
})

test('horas pico', () => {
  assert.equal(textoHoras(horas()), '')
  assert.equal(textoHoras(horas([3, 1])), 'Fue a las 3:00')
  assert.equal(textoHoras(horas([3, 1], [14, 1])), 'Fueron a las 3:00 y 14:00')
  assert.equal(textoHoras(horas([3, 1], [14, 4])), 'Hora pico: 14:00 (4 llamadas)')
  assert.equal(textoHoras(horas([3, 2], [14, 2])), 'Horas pico: 3:00 y 14:00 (2 llamadas cada una)')
  assert.equal(textoHoras(horas([1, 1], [2, 1], [3, 1], [4, 1])), 'Sin una hora pico: 4 horas con 1 llamada cada una')
})

test('búsqueda sin acentos', () => {
  assert.equal(sinAcentos('Benito Juárez'), 'benito juarez')
})

test('centro de un polígono', () => {
  const cuadro = [[0, 0], [2, 0], [2, 2], [0, 2], [0, 0]]
  assert.deepEqual(centro({ type: 'Polygon', coordinates: [cuadro] }), [1, 1])
})

test('zona respecto al centro', () => {
  assert.equal(zona([-110.955, 29.076]), 'centro')
  assert.equal(zona([-110.955, 29.13]), 'norte')
  assert.equal(zona([-111.02, 29.076]), 'poniente')
  assert.equal(zona([-110.9, 29.12]), 'nororiente')
  assert.equal(zona([-111.94, 28.82]), 'Bahía de Kino')
  assert.equal(zona([-111.49, 28.84]), 'Poblado Miguel Alemán')
})

test('solo los nombres repetidos llevan zona, y número si empatan', () => {
  const marcas = distinguir([
    { id: 1, nombre: 'Sahuaro Final', centro: [-110.955, 29.13] },
    { id: 2, nombre: 'Sahuaro Final', centro: [-110.955, 29.14] },
    { id: 3, nombre: 'Sahuaro Final', centro: [-111.02, 29.076] },
    { id: 4, nombre: 'Modelo', centro: [-110.955, 29.13] },
  ])
  assert.deepEqual([...marcas].sort(), [[1, 'norte 1'], [2, 'norte 2'], [3, 'poniente']])
})

test('periodo del compuesto de calor', () => {
  assert.equal(periodo('2025-08-13', '2025-08-20'), '13 al 20 de agosto de 2025')
  assert.equal(periodo('2025-06-28', '2025-07-05'), '28 de junio al 5 de julio de 2025')
  assert.equal(periodo('2024-12-30', '2025-01-06'), '30 de diciembre de 2024 al 6 de enero de 2025')
})

test('cifras de contexto en es-MX', () => {
  assert.equal(cifra(0.817), '0.817')
  assert.equal(cifra(35257), '35,257')
  assert.equal(cifra(22.4), '22.4')
})

import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fraseGeneral, fraseTormenta } from './lluvia.ts'

const dia = { mm: [], aeropuerto: [], pico: 2 }

test('frase de la tormenta', () => {
  assert.equal(
    fraseTormenta({ ...dia, inicio: '2022-07-16T00:00', horas_despues: 2 }, '2022-07-16'),
    'El aeropuerto reportó lluvia desde las 0:00; el pico de llamadas llegó 2 horas después.',
  )
  assert.match(fraseTormenta({ ...dia, inicio: '2022-07-15T23:00', horas_despues: 0 }, '2022-07-16'), /23:00 del día anterior; .* en la misma hora\.$/)
  assert.match(fraseTormenta({ ...dia, inicio: null, horas_despues: null }, '2022-06-29'), /no reportó lluvia en las horas previas/)
})

test('frase general con los números de la respuesta', () => {
  const g = { episodios: 7, seco_antes: 12, desde: '2019-01-01', hasta: '2024-03-31', horas: [-1, 0, 1], veces: [1, 2.5, 3.1], llamadas: [], usual: [] }
  assert.equal(
    fraseGeneral(g),
    'Cuando empieza a llover, las llamadas suben a 2.5 veces lo usual en esa misma hora y llegan al máximo una hora después (3.1 veces). Promedio de 7 inicios de lluvia, 2019 a marzo de 2024.',
  )
})

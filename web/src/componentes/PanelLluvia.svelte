<script lang="ts">
  import { actual, app, base } from '../estado.svelte'
  import { color, grafica } from '../grafica'
  import { AVISO_ESTIMACION, AVISOS, fraseGeneral, fraseTormenta, mm } from '../lluvia'

  const lluvia = $derived(actual.tormenta!.lluvia)
  const total = $derived(Math.round(lluvia.mm.reduce((a, b) => a + b, 0) * 10) / 10)
  const general = $derived(base.lluvia)
  const signo = (h: number) => (h > 0 ? `+${h} h` : h ? `${h} h` : 'inicio')

  const curva = grafica(() => {
    void app.modo
    const g = general!
    const texto = color('--tinta2')
    const eje = { stroke: texto, font: '11px "Mona Sans Variable", system-ui', ticks: { show: false }, grid: { stroke: color('--tenue'), width: 1 } }
    return {
      datos: [g.horas, g.veces, g.horas.map(() => 1)],
      opciones: {
        padding: [6, 10, 0, 0],
        legend: { show: false },
        cursor: { show: false },
        scales: { x: { time: false }, y: { range: [0, Math.ceil(Math.max(...g.veces))] } },
        axes: [
          { ...eje, size: 22, gap: 2, splits: () => [-3, 0, 3, 6], values: (_, v) => v.map(signo) },
          { ...eje, size: 30, gap: 4, splits: () => [1, 3, 5, 7].filter((n) => n <= Math.ceil(Math.max(...g.veces))), values: (_, v) => v.map((n) => `${n}×`) },
        ],
        series: [
          {},
          { stroke: color('--acento'), width: 2.5, points: { show: true, size: 5, fill: color('--acento') } },
          { stroke: texto, width: 1, dash: [4, 4], points: { show: false } },
        ],
      },
    }
  })
</script>

<p class="frase"><b>Esta tormenta.</b> {fraseTormenta(lluvia, app.fecha)}</p>
{#if general}
  <figure>
    <figcaption>Llamadas contra lo usual (línea punteada), desde que empieza a llover</figcaption>
    <div class="curva" role="img" aria-label={fraseGeneral(general)} {@attach curva}></div>
  </figure>
  <p class="frase"><b>En general.</b> {fraseGeneral(general)}</p>
{:else}
  <p class="nota">El promedio general de la lluvia no está disponible.</p>
{/if}
<p class="nota">
  {total ? `Estimación para este día: ${mm(total)}.` : 'La estimación no marca milímetros este día; puede haber fallado.'}
</p>
<ul class="advertencias nota">
  {#each [...AVISOS, AVISO_ESTIMACION] as a (a)}<li>{a}</li>{/each}
</ul>
<p class="nota">
  Fuentes: <a href="https://open-meteo.com/" target="_blank" rel="noreferrer">Open-Meteo</a> (estimación, CC BY 4.0) y
  <a href="https://mesonet.agron.iastate.edu/" target="_blank" rel="noreferrer">Iowa Environmental Mesonet</a> (reportes del aeropuerto).
</p>

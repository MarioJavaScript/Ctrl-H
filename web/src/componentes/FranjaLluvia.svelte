<script lang="ts">
  import uPlot from 'uplot'
  import type { LluviaDia } from '../api'
  import { app } from '../estado.svelte'
  import { color, grafica } from '../grafica'
  import Icono from './Icono.svelte'

  let { lluvia }: { lluvia: LluviaDia } = $props()

  // La escala tiene un piso para que una llovizna no parezca aguacero.
  const tope = $derived(Math.max(5, ...lluvia.mm))

  const estimada = grafica(() => {
    void app.modo
    const agua = color('--agua')
    return {
      // Una llovizna de décimas también se tiene que ver.
      datos: [lluvia.mm.map((_, h) => h), lluvia.mm.map((v) => (v ? Math.max(v, tope * 0.18) : null))],
      opciones: {
        padding: [0, 0, 0, 0],
        legend: { show: false },
        cursor: { show: false },
        axes: [{ show: false }, { show: false }],
        scales: { x: { time: false, range: [-0.5, 23.5] }, y: { dir: -1, range: [0, tope] } },
        series: [{}, { fill: agua, stroke: agua, width: 0, points: { show: false }, paths: uPlot.paths.bars!({ size: [0.6, 16] }) }],
      },
    }
  })
</script>

<div class="estimada" {@attach estimada}></div>
<div class="reportes">
  {#each lluvia.aeropuerto as r, h (h)}
    <i class={[r === null ? 'sin-reporte' : r ? 'llovio' : 'seca', h === app.hora && 'ahora']}>
      {#if r}<Icono nombre="gota" />{/if}
    </i>
  {/each}
</div>

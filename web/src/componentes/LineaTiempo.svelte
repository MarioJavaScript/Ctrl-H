<script lang="ts">
  import { contar, llamadas, rangoHora } from '../calculo'
  import { actual, alternar, app, pausar } from '../estado.svelte'
  import Icono from './Icono.svelte'

  const horas = $derived(actual.tormenta?.horas ?? Array<number>(24).fill(0))
  const mayor = $derived(Math.max(1, ...horas))
  const cuenta = $derived(contar(horas, app.hora, app.acumulado))
  let sobre = $state<number | null>(null)

  function alPasar(e: PointerEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    sobre = Math.min(23, Math.max(0, Math.floor(((e.clientX - r.left) / r.width) * 24)))
  }
</script>

<section class="tiempo" aria-label="Línea del tiempo">
  <div class="encabezado">
    <button type="button" class="play" aria-label={app.reproduciendo ? 'Pausar' : 'Reproducir la tormenta'} disabled={!actual.tormenta?.total} onclick={alternar}>
      <Icono nombre={app.reproduciendo ? 'pausa' : 'reproducir'} />
    </button>
    <p class="reloj">
      <b>{rangoHora(app.hora)}</b>
      <span>
        {#if actual.tormenta}
          {llamadas(cuenta)} {app.acumulado ? 'desde las 0:00' : 'en esta hora'}
        {:else}
          Sin datos todavía
        {/if}
      </span>
    </p>
    <div class="segmentado" role="group" aria-label="Qué llamadas mostrar en el mapa">
      <button type="button" aria-pressed={app.acumulado} onclick={() => (app.acumulado = true)}>Acumulado</button>
      <button type="button" aria-pressed={!app.acumulado} onclick={() => (app.acumulado = false)}>Solo esta hora</button>
    </div>
  </div>

  <div class={['grafica', app.acumulado && 'acumulada']}>
    <div class="columnas" aria-hidden="true">
      {#each horas as n, h (h)}
        <i class={{ ahora: h === app.hora, pasada: h < app.hora, sobre: h === sobre }} style:--v={n / mayor}></i>
      {/each}
    </div>
    <input
      type="range"
      min="0"
      max="23"
      step="1"
      aria-label="Hora del día"
      aria-valuetext="{rangoHora(app.hora)}, {llamadas(horas[app.hora])} en la ciudad"
      value={app.hora}
      oninput={(e) => (pausar(), (app.hora = e.currentTarget.valueAsNumber))}
      onpointermove={alPasar}
      onpointerleave={() => (sobre = null)}
    />
    {#if sobre !== null}
      <output class="globo" style:left="{((sobre + 0.5) / 24) * 100}%">{sobre}:00, {llamadas(horas[sobre])}</output>
    {/if}
  </div>
  <div class="ejes marcas" aria-hidden="true">
    {#each [0, 6, 12, 18, 23] as h (h)}<span style:left="{((h + 0.5) / 24) * 100}%">{h}:00</span>{/each}
  </div>
</section>

<script lang="ts">
  import type { Calor } from '../api'
  import { CLASES, periodo } from '../calculo'
  import { actual, app } from '../estado.svelte'
  import { RAMPA } from '../mapa/estilo'
  import ClaveLluvia from './ClaveLluvia.svelte'
  import Icono from './Icono.svelte'

  let { bloques, arroyos, calor, datos, error }: { bloques: boolean; arroyos: boolean; calor: boolean; datos: Calor | null; error: string } = $props()

  const maximo = $derived(Math.max(0, ...(actual.tormenta?.lluvia.mm ?? [])))
</script>

<div class={['leyenda', calor && 'de-calor']}>
  {#if calor}
    <h2>Calor de noche</h2>
    {#if datos}
      <i class="rampa" style:background="linear-gradient(to right, {datos.colores.join(', ')})"></i>
      <p class="extremos"><span>{datos.minimo} °C o menos</span><span>{datos.maximo} °C o más</span></p>
      <p>Temperatura de la superficie de noche, no del aire. Celdas de ~1&nbsp;km.</p>
      <p>Medida del {periodo(datos.inicio, datos.fin)}.</p>
    {:else}
      <p role="status">{error || 'Cargando el calor.'}</p>
    {/if}
  {:else}
    <h2>Llamadas por colonia</h2>
    <ul>
      {#each CLASES as c, i (c.desde)}
        <li><i style:background={RAMPA[app.modo][i]}></i>{c.texto}</li>
      {/each}
    </ul>
    <p>Sin color: ninguna llamada</p>
    {#if bloques}<p class="altura">Más alto, más llamadas</p>{/if}
  {/if}
  {#if arroyos}
    <!-- En computadora flota junto a los controles para no hacer más alta la franja de abajo. -->
    <p class="clave-arroyos" data-panel>
      <Icono nombre="arroyo" />
      <span><b>Arroyos:</b> la flecha indica hacia dónde corre el agua (INEGI, 1:50 000). Son cauces, casi siempre secos salvo cuando llueve: no indica que hoy lleven agua.</span>
    </p>
  {/if}
  <div class="clave-escritorio"><ClaveLluvia {maximo} /></div>
</div>

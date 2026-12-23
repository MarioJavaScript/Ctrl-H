<script lang="ts">
  import { CLASES } from '../calculo'
  import { actual, app } from '../estado.svelte'
  import { RAMPA } from '../mapa/estilo'
  import ClaveLluvia from './ClaveLluvia.svelte'
  import Icono from './Icono.svelte'

  let { bloques, arroyos }: { bloques: boolean; arroyos: boolean } = $props()

  const maximo = $derived(Math.max(0, ...(actual.tormenta?.lluvia.mm ?? [])))
</script>

<div class="leyenda">
  <h2>Llamadas por colonia</h2>
  <ul>
    {#each CLASES as c, i (c.desde)}
      <li><i style:background={RAMPA[app.modo][i]}></i>{c.texto}</li>
    {/each}
  </ul>
  <p>Sin color: ninguna llamada</p>
  {#if bloques}<p class="altura">Más alto, más llamadas</p>{/if}
  {#if arroyos}
    <!-- En computadora flota junto a los controles para no hacer más alta la franja de abajo. -->
    <p class="clave-arroyos" data-panel>
      <Icono nombre="arroyo" />
      <span><b>Arroyos:</b> la flecha indica hacia dónde corre el agua (INEGI, 1:50 000). Son cauces, casi siempre secos salvo cuando llueve: no indica que hoy lleven agua.</span>
    </p>
  {/if}
  <div class="clave-escritorio"><ClaveLluvia {maximo} /></div>
</div>

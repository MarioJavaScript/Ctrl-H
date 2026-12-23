<script lang="ts">
  import { CLASES } from '../calculo'
  import { actual, app } from '../estado.svelte'
  import { RAMPA } from '../mapa/estilo'
  import ClaveLluvia from './ClaveLluvia.svelte'

  let { bloques }: { bloques: boolean } = $props()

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
  <div class="clave-escritorio"><ClaveLluvia {maximo} /></div>
</div>

<script lang="ts">
  import { CLASES } from '../calculo'
  import { app } from '../estado.svelte'
  import { RAMPA } from '../mapa/estilo'

  let { bloques }: { bloques: boolean } = $props()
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
</div>

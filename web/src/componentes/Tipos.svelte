<script lang="ts">
  import { NOMBRES_TIPO } from '../calculo'
  import { base } from '../estado.svelte'

  let { valores }: { valores: number[] } = $props()
  const mayor = $derived(Math.max(1, ...valores))
</script>

<ul class="tipos" aria-label="Llamadas por tipo">
  {#each base.meta?.tipos_tormenta ?? [] as tipo, i (tipo)}
    <li class={[!valores[i] && 'cero']}>
      <span>{NOMBRES_TIPO[tipo] ?? tipo}</span><b>{valores[i]}</b>
      <i><i style:width="{(valores[i] / mayor) * 100}%"></i></i>
    </li>
  {/each}
</ul>

<script lang="ts">
  import { lente } from '../lente'
  import type { Mapa } from '../mapa/mapa'
  import Icono from './Icono.svelte'

  let { mapa, tresD = $bindable(), foto = $bindable(), arroyos = $bindable(), calor = $bindable() }: { mapa: Mapa; tresD: boolean; foto: boolean; arroyos: boolean; calor: boolean } =
    $props()
</script>

<div class="controles vidrio" role="group" aria-label="Controles del mapa" data-panel {@attach lente}>
  <button type="button" class="texto" aria-label={tresD ? 'Ver el mapa plano' : 'Ver el mapa en 3D'} onclick={() => (tresD = !tresD)}>{tresD ? '2D' : '3D'}</button>
  <button type="button" aria-label="Foto aérea" title="Foto aérea" aria-pressed={foto} onclick={() => (foto = !foto)}><Icono nombre="foto" /></button>
  <button type="button" aria-label="Arroyos" title="Arroyos" aria-pressed={arroyos} onclick={() => (arroyos = !arroyos)}><Icono nombre="arroyo" /></button>
  <button type="button" aria-label="Calor de noche" title="Calor de noche" aria-pressed={calor} onclick={() => (calor = !calor)}><Icono nombre="calor" /></button>
  <button type="button" class="zoom" aria-label="Acercar" title="Acercar" onclick={() => mapa.acercar(1)}><Icono nombre="mas" /></button>
  <button type="button" class="zoom" aria-label="Alejar" title="Alejar" onclick={() => mapa.acercar(-1)}><Icono nombre="menos" /></button>
  <button type="button" aria-label="Ver toda la ciudad" title="Ver toda la ciudad" onclick={() => mapa.ciudad()}><Icono nombre="ciudad" /></button>
</div>

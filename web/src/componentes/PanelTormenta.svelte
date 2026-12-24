<script lang="ts">
  import { llamadas } from '../calculo'
  import { actual, app, cargar, derivado } from '../estado.svelte'
  import PanelLluvia from './PanelLluvia.svelte'
  import Tipos from './Tipos.svelte'
  import Tormentas from './Tormentas.svelte'

  let detalles = $state(false)
  let verLluvia = $state(false)
  const t = $derived(actual.tormenta)
</script>

<section class="panel tormenta" aria-label="Tormenta" aria-busy={app.cargando}>
  <Tormentas />

  <div class="cuerpo">

  {#if app.error}
    <div class="estado" role="alert">
      <p><b>No se pudieron cargar los datos.</b> {app.error}</p>
      <button type="button" class="accion" onclick={cargar}>Reintentar</button>
    </div>
  {:else if !t}
    <div class="esqueleto" aria-label="Cargando la tormenta"><i></i><i></i><i></i></div>
  {:else if !t.total}
    <p class="estado">Este día no hubo llamadas de tormenta. Elige otra fecha de la lista.</p>
  {:else}
    <div class="cifra">
      <span class="num">{t.total}</span>
      <p>
        llamadas al 911 en la ciudad
        {#if t.veces !== null}
          <strong>{t.veces.toLocaleString('es-MX')} veces lo de un día normal</strong>
        {/if}
      </p>
    </div>
    <p class="ver-mas">
      <button type="button" aria-expanded={detalles} onclick={() => (detalles = !detalles)}>
        {detalles ? 'Ocultar detalles' : 'Ver tipos, lluvia y detalles'}
      </button>
      <a href="/metodo.html">Fuentes y método</a>
    </p>
    <div class={['detalles', detalles && 'abiertos']}>
      <div class="segmentado pestanas" role="group" aria-label="Qué detalles ver">
        <button type="button" aria-pressed={!verLluvia} onclick={() => (verLluvia = false)}>Llamadas</button>
        <button type="button" aria-pressed={verLluvia} onclick={() => (verLluvia = true)}>Lluvia</button>
      </div>
      <div class="pilas">
      <div class={['pila', verLluvia && 'oculta']}>
      <p class="nota">Un día normal es el promedio diario del mismo año, sin contar este día.</p>
      <Tipos valores={t.tipos} />
      {#if derivado.sinUbicar}
        <p class="nota sin-ubicar">
          {#if derivado.sinUbicar === 1}
            1 de estas llamadas no se puede ubicar en el mapa: no coincide con ninguna colonia.
          {:else}
            <b>{llamadas(derivado.sinUbicar)}</b> de estas no se pueden ubicar en el mapa: no coinciden con ninguna colonia.
          {/if}
        </p>
      {/if}
      </div>
      {#if verLluvia}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex: la zona se desplaza con el teclado -->
        <div class="pila de-lluvia" role="region" aria-label="Lluvia y llamadas" tabindex="0"><PanelLluvia /></div>
      {/if}
      </div>
    </div>
  {/if}
  </div>
</section>

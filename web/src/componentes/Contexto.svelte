<script lang="ts">
  import { pedir, type Indicador } from '../api'
  import { cifra } from '../calculo'
  import { lente } from '../lente'
  import Icono from './Icono.svelte'

  let ventana: HTMLDialogElement
  let lista = $state.raw<Indicador[]>()
  let error = $state('')

  // Se pide al abrir; si falla, al volver a abrir se reintenta.
  function abrir() {
    ventana.showModal()
    if (lista) return
    error = ''
    pedir<Indicador[]>('/api/contexto')
      .then((l) => (lista = l))
      .catch((e) => (error = e.message))
  }
</script>

<button type="button" class="boton-contexto vidrio" aria-haspopup="dialog" aria-label="Hermosillo en contexto" title="Hermosillo en contexto" onclick={abrir} data-panel {@attach lente}>
  <Icono nombre="contexto" /><span>Contexto</span>
</button>

<!-- El diálogo nativo ya cierra con Escape y devuelve el foco; tocar fuera cae en el propio elemento. -->
<dialog bind:this={ventana} class="contexto" aria-labelledby="titulo-contexto" onclick={(e) => e.target === ventana && ventana.close()}>
  <div class="hoja-contexto">
    <header>
      <h2 id="titulo-contexto">Hermosillo en contexto</h2>
      <button type="button" class="redondo" aria-label="Cerrar" onclick={() => ventana.close()}><Icono nombre="cerrar" /></button>
    </header>
    <p>Estos datos no existen por colonia. Describen al municipio, a la zona metropolitana o al estado, según el caso.</p>
    {#if lista}
      <ul>
        {#each lista as i (i.id)}
          <li>
            <p class="dato"><b>{cifra(i.valor)}</b> <span>{i.unidad}</span></p>
            <p class="donde">{i.lugar} · {i.anio}</p>
            <h3>{i.nombre}</h3>
            <p>{i.nota}</p>
            <p class="de">Fuente: <a href={i.url} target="_blank" rel="noreferrer">{i.fuente}</a></p>
          </li>
        {/each}
      </ul>
    {:else}
      <p role="status">{error || 'Cargando los indicadores.'}</p>
    {/if}
    <p class="final">No explican las llamadas al 911.</p>
  </div>
</dialog>

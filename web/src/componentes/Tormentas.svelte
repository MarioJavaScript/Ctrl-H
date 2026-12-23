<script lang="ts">
  import { tick } from 'svelte'
  import { fechaLarga, llamadas } from '../calculo'
  import { actual, app, base, elegirTormenta } from '../estado.svelte'
  import Icono from './Icono.svelte'

  let abierto = $state(false)
  let recientes = $state(false)
  let caja: HTMLElement
  let boton: HTMLButtonElement

  const orden = $derived(recientes ? base.tormentas.toSorted((a, b) => b.fecha.localeCompare(a.fecha)) : base.tormentas)
  const indice = $derived(orden.findIndex((t) => t.fecha === app.fecha))
  const mayor = $derived(base.tormentas[0]?.total ?? 1)
  const total = $derived(orden[indice]?.total ?? actual.tormenta?.total)

  async function abrir() {
    abierto = !abierto
    if (!abierto) return
    await tick()
    const el = caja.querySelector<HTMLElement>('[aria-selected="true"]') ?? caja.querySelector<HTMLElement>('[role="option"]')
    el?.focus()
  }

  function cerrar() {
    abierto = false
    boton.focus()
  }

  function elegir(fecha: string) {
    cerrar()
    elegirTormenta(fecha)
  }

  function teclas(e: KeyboardEvent) {
    if (e.key === 'Escape' && abierto) {
      e.stopPropagation()
      cerrar()
      return
    }
    const opciones = [...caja.querySelectorAll<HTMLElement>('[role="option"]')]
    const i = opciones.indexOf(document.activeElement as HTMLElement)
    const destino = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: opciones.length - 1 }[e.key]
    if (i < 0 || destino === undefined) return
    e.preventDefault()
    opciones[destino]?.focus()
  }
</script>

<svelte:window onpointerdown={(e) => abierto && !caja.contains(e.target as Node) && (abierto = false)} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="tormentas" bind:this={caja} onkeydown={teclas} onfocusout={(e) => e.relatedTarget && !caja.contains(e.relatedTarget as Node) && (abierto = false)}>
  <button type="button" class="redondo" aria-label="Tormenta anterior de la lista" disabled={indice <= 0} onclick={() => elegirTormenta(orden[indice - 1].fecha)}>
    <Icono nombre="anterior" />
  </button>
  <button bind:this={boton} type="button" class="fecha" aria-haspopup="listbox" aria-expanded={abierto} onclick={abrir}>
    <span>{fechaLarga(app.fecha)}</span>
    <Icono nombre="abajo" />
    <span class="oculto">{total === undefined ? '' : `, ${llamadas(total)}. Elegir otra tormenta`}</span>
  </button>
  <button type="button" class="redondo" aria-label="Tormenta siguiente de la lista" disabled={!orden.length || indice === orden.length - 1} onclick={() => elegirTormenta(orden[indice + 1].fecha)}>
    <Icono nombre="siguiente" />
  </button>

  {#if abierto}
    <div class="desplegable lista-tormentas">
      <div class="orden segmentado" role="group" aria-label="Ordenar las tormentas">
        <button type="button" aria-pressed={!recientes} onclick={() => (recientes = false)}>Más llamadas</button>
        <button type="button" aria-pressed={recientes} onclick={() => (recientes = true)}>Más recientes</button>
      </div>
      <ul role="listbox" aria-label="Las {base.tormentas.length} tormentas con más llamadas">
        {#each orden as t (t.fecha)}
          <li role="presentation">
            <button type="button" role="option" aria-selected={t.fecha === app.fecha} onclick={() => elegir(t.fecha)}>
              <span>{fechaLarga(t.fecha)}</span>
              <b>{t.total}</b>
              <i style:width="{(t.total / mayor) * 100}%"></i>
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

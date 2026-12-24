<script lang="ts">
  import { sinAcentos, llamadas } from '../calculo'
  import { app, derivado } from '../estado.svelte'
  import { lente } from '../lente'
  import Icono from './Icono.svelte'

  let texto = $state('')
  let abierto = $state(false)
  let enCelular = $state(false)
  let activa = $state(0)
  let campo: HTMLInputElement

  const lista = $derived([...derivado.nombres].map(([id, p]) => ({ id, ...p, clave: sinAcentos(p.nombre) })))

  const resultados = $derived.by(() => {
    const q = sinAcentos(texto.trim())
    if (!q) return []
    const total = (id: number) => derivado.porColonia.get(id)?.total ?? 0
    return lista
      .filter((c) => c.clave.includes(q))
      .sort((a, b) => Number(b.clave.startsWith(q)) - Number(a.clave.startsWith(q)) || total(b.id) - total(a.id) || a.nombre.localeCompare(b.nombre))
      .slice(0, 8)
  })

  function cerrar() {
    abierto = false
    enCelular = false
    texto = ''
    campo.blur()
  }

  function elegir(id: number) {
    app.seleccion = id
    cerrar()
  }

  function teclas(e: KeyboardEvent) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      activa = (activa + (e.key === 'ArrowDown' ? 1 : -1) + resultados.length) % (resultados.length || 1)
    } else if (e.key === 'Enter' && resultados[activa]) elegir(resultados[activa].id)
    else if (e.key === 'Escape') {
      e.stopPropagation()
      cerrar()
    }
  }

  export async function abrir() {
    enCelular = true
    requestAnimationFrame(() => campo.focus())
  }
</script>

<div class={['buscador', enCelular && 'en-celular']}>
  <button type="button" class="boton-buscar vidrio" aria-label="Buscar una colonia" onclick={abrir} {@attach lente}><Icono nombre="lupa" /></button>
  <div class="campo vidrio" {@attach lente}>
    <Icono nombre="lupa" />
    <input
      bind:this={campo}
      bind:value={texto}
      type="text"
      role="combobox"
      aria-label="Buscar una colonia"
      aria-expanded={abierto && !!texto}
      aria-controls="resultados"
      aria-autocomplete="list"
      aria-activedescendant={abierto && resultados[activa] ? `res-${resultados[activa].id}` : undefined}
      placeholder="Buscar una colonia"
      autocomplete="off"
      enterkeyhint="search"
      onfocus={() => (abierto = true)}
      oninput={() => ((abierto = true), (activa = 0))}
      onblur={() => setTimeout(() => document.activeElement !== campo && cerrar(), 150)}
      onkeydown={teclas}
    />
    <button type="button" class="quitar" aria-label="Cerrar la búsqueda" onclick={cerrar}><Icono nombre="cerrar" /></button>
  </div>
  {#if abierto && texto.trim()}
    <ul id="resultados" class="desplegable" role="listbox" aria-label="Colonias encontradas">
      {#each resultados as c, i (c.id)}
        <li
          id="res-{c.id}"
          role="option"
          aria-selected={i === activa}
          onpointerdown={(e) => (e.preventDefault(), elegir(c.id))}
          onpointerenter={() => (activa = i)}
        >
          <span>{c.nombre}<small>{c.tipo.toLowerCase()}{c.zona ? `, ${c.zona}` : ''}</small></span>
          {#if derivado.porColonia.has(c.id)}<b>{llamadas(derivado.porColonia.get(c.id)!.total)}</b>{/if}
        </li>
      {:else}
        <li class="vacio">Ninguna colonia se llama así en el mapa.</li>
      {/each}
    </ul>
  {/if}
</div>

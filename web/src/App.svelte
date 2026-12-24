<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { pedir, type Calor } from './api'
  import Buscador from './componentes/Buscador.svelte'
  import Contexto from './componentes/Contexto.svelte'
  import Controles from './componentes/Controles.svelte'
  import Icono from './componentes/Icono.svelte'
  import Leyenda from './componentes/Leyenda.svelte'
  import LineaTiempo from './componentes/LineaTiempo.svelte'
  import PanelColonia from './componentes/PanelColonia.svelte'
  import PanelTormenta from './componentes/PanelTormenta.svelte'
  import { fechaLarga, llamadas } from './calculo'
  import { actual, alternar, app, base, cambiarModo, cargar, derivado } from './estado.svelte'
  import { lente } from './lente'
  import type { Mapa } from './mapa/mapa'

  const consulta = matchMedia('(max-width: 1100px)')
  let movil = $state(consulta.matches)
  let lienzo: HTMLElement
  let mapa = $state.raw<Mapa>()
  let sinMapa = $state('')
  let tresD = $state(true)
  let foto = $state(false)
  let arroyos = $state(false)
  let bloques = $state(false)
  let calor = $state(false)
  let datosCalor = $state.raw<Calor | null>(null)
  let errorCalor = $state('')

  // El calor se pide la primera vez que se enciende; si falla, al volver a encender se reintenta.
  $effect(() => {
    if (!calor || datosCalor) return
    errorCalor = ''
    pedir<Calor>('/datos/calor.json')
      .then((d) => (datosCalor = d))
      .catch((e) => (errorCalor = e.message))
  })
  const enCalor = $derived(calor && !!datosCalor)
  let altoHoja = $state(0)
  let altoAbajo = $state(0)

  // La atribución y el panel lateral quedan siempre encima de lo de abajo.
  $effect(() => document.documentElement.style.setProperty('--pie', `${movil ? altoHoja + 14 : altoAbajo + 26}px`))

  onMount(() => {
    const cambio = () => (movil = consulta.matches)
    consulta.addEventListener('change', cambio)
    cargar()
    return () => {
      consulta.removeEventListener('change', cambio)
      mapa?.destruir()
    }
  })

  // El mapa se pide cuando ya están las colonias; la interfaz pinta antes.
  let pedido = false
  $effect(() => {
    const geo = base.geo
    if (!geo || pedido) return
    pedido = true
    if (!document.createElement('canvas').getContext('webgl2')) {
      sinMapa = 'Este navegador no puede dibujar el mapa (le falta WebGL 2). Las cifras y la línea del tiempo sí funcionan.'
      return
    }
    import('./mapa/mapa')
      .then((m) => m.crearMapa(lienzo, { geo, modo: untrack(() => app.modo), alTocar: (id) => (app.seleccion = id), alBloques: (v) => (bloques = v) }))
      .then((m) => (mapa = m))
      .catch((e) => {
        console.error(e)
        sinMapa = 'No se pudo abrir el mapa. Las cifras y la línea del tiempo sí funcionan; recarga la página para intentar de nuevo.'
      })
  })

  $effect(() => mapa?.modo(app.modo))
  $effect(() => mapa?.foto(foto))
  $effect(() => mapa?.arroyos(arroyos))
  $effect(() => mapa?.calor(calor ? datosCalor : null))
  $effect(() => mapa?.tresD(tresD))
  $effect(() => mapa?.seleccionar(app.seleccion))

  $effect(() => mapa?.pintar(derivado.conteos(app.acumulado)))

  $effect(() => {
    // Los pines dicen lo mismo que el color: la hora o el acumulado.
    const lista = [...derivado.conteos(app.acumulado)].map(([id, n]) => ({ id, n, nombre: derivado.nombres.get(id)?.nombre ?? '' }))
    lista.sort((a, b) => b.n - a.n || a.nombre.localeCompare(b.nombre))
    // La colonia elegida puede no estar entre las primeras.
    mapa?.pines(lista.slice(0, 40).concat(lista.slice(40).filter((p) => p.id === app.seleccion)))
  })

  // Pulso en las colonias que reciben llamadas al cambiar la hora.
  let previa = untrack(() => app.hora)
  $effect(() => {
    const hora = app.hora
    if (hora === previa) return
    previa = hora
    untrack(() => mapa?.pulso([...derivado.porColonia].filter(([, c]) => c.horas[hora]).map(([id]) => id)))
  })

  // Liga compartible.
  $effect(() => {
    const q = new URLSearchParams({ t: app.fecha, h: String(app.hora) })
    if (app.seleccion !== null) q.set('c', String(app.seleccion))
    if (base.meta) history.replaceState(null, '', `?${q}`)
  })

  const anuncio = $derived.by(() => {
    const t = actual.tormenta
    if (!t) return ''
    if (app.seleccion === null) return `Tormenta del ${fechaLarga(t.fecha)}: ${llamadas(t.total)}.`
    const nombre = derivado.nombres.get(app.seleccion)?.nombre
    return `${nombre}: ${llamadas(derivado.porColonia.get(app.seleccion)?.total ?? 0)} de tormenta.`
  })

  function teclas(e: KeyboardEvent) {
    const el = e.target as HTMLElement
    // Con un diálogo abierto, las teclas son suyas.
    if (document.querySelector('dialog[open]')) return
    if (e.key === 'Escape') app.seleccion = null
    else if (e.code === 'Space' && !e.repeat && !el.closest('button, a, input[type="text"], summary')) {
      e.preventDefault()
      alternar()
    }
  }
</script>

<svelte:window onkeydown={teclas} />

<main>
  <div class="mapa" bind:this={lienzo}></div>
  {#if sinMapa}<p class="sin-mapa vidrio">{sinMapa}</p>{/if}

  <header class="barra">
    <h1 data-panel class="marca">
      <svg viewBox="0 0 34 34" aria-hidden="true"><rect x="2" y="2" width="30" height="30" rx="10" /><path d="M12 10.5v13M22 10.5v13M12 17h10" /></svg>
      Ctrl-H
    </h1>
    <div class="sitio-buscar" data-panel><Buscador /></div>
    <p class="aviso" data-panel><Icono nombre="aviso" />{base.meta?.aviso ?? 'Son llamadas al 911, no hechos confirmados'}<a href="/metodo.html">Fuentes y método</a></p>
    <Contexto />
    <button type="button" class="interruptor vidrio" role="switch" aria-checked={app.modo === 'noche'} aria-label="Modo noche" onclick={cambiarModo} data-panel {@attach lente}>
      <span class="perilla"></span><Icono nombre="sol" /><Icono nombre="luna" />
    </button>
  </header>

  {#if mapa}<Controles {mapa} bind:tresD bind:foto bind:arroyos bind:calor />{/if}

  <div class={['hoja', movil && 'vidrio', app.seleccion !== null && 'con-colonia', calor && 'con-calor']} bind:offsetHeight={altoHoja} data-abajo={movil ? '' : undefined} data-panel={movil ? '' : undefined} {@attach movil && lente}>
    <!-- En celular se desplaza por dentro: el vidrio de la hoja se queda quieto. -->
    <div class="rollo">
    {#key movil}
      <div class={['lateral', !movil && 'vidrio']} data-panel={movil ? undefined : ''} {@attach !movil && lente}>
        {#if app.seleccion !== null}<PanelColonia />{:else}<PanelTormenta />{/if}
      </div>
      <div class="abajo" bind:offsetHeight={altoAbajo} data-abajo={movil ? undefined : ''}>
        <div class={['caja-tiempo', !movil && 'vidrio']} data-panel={movil ? undefined : ''} {@attach !movil && lente}><LineaTiempo {enCalor} /></div>
        <div class={['caja-leyenda', !movil && 'vidrio']} data-panel={movil ? undefined : ''} {@attach !movil && lente}><Leyenda {bloques} {arroyos} {calor} datos={datosCalor} error={errorCalor} /></div>
      </div>
    {/key}
    </div>
  </div>

  <p class="oculto" aria-live="polite">{anuncio}</p>
</main>

/** El mapa: cámara, colores por colonia, pines y pulsos. Se carga aparte para que la interfaz pinte antes. */
import * as maplibregl from 'maplibre-gl'
import urlTrabajador from 'maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url'
import { Protocol } from 'pmtiles'
import 'maplibre-gl/dist/maplibre-gl.css'
import type { Calor, Colonias } from '../api'
import { centro, llamadas } from '../calculo'
import { ponerFlecha } from './arroyos'
import { altura, estilo, HUNDIR, METROS, type Modo, type Opciones } from './estilo'

maplibregl.setWorkerUrl(urlTrabajador)
maplibregl.addProtocol('pmtiles', new Protocol().tile)

/** La ciudad para el encuadre, [[oeste, sur], [este, norte]]. Los límites llegan hasta Bahía de Kino. */
const CIUDAD: maplibregl.LngLatBoundsLike = [[-111.095, 28.99], [-110.86, 29.2]]
const LIMITES: maplibregl.LngLatBoundsLike = [[-112.35, 28.45], [-110.35, 29.7]]

export interface Pin {
  id: number
  nombre: string
  n: number
}

interface Config {
  geo: Colonias
  modo: Modo
  alTocar: (id: number | null) => void
  /** Avisa cuando los bloques de las colonias se ven o dejan de verse. */
  alBloques: (visibles: boolean) => void
}

/** Solo se usa un archivo de teselas si ya está completo: puede faltar o estar generándose. */
const hay = (archivo: string) =>
  fetch(`/datos/${archivo}.pmtiles`, { method: 'HEAD' }).then(
    (r) => r.ok && Number(r.headers.get('content-length')) > 127,
    () => false,
  )

export async function crearMapa(contenedor: HTMLElement, { geo, modo, alTocar, alBloques }: Config) {
  const movil = matchMedia('(max-width: 1100px)')
  const quieto = matchMedia('(prefers-reduced-motion: reduce)').matches
  const tactil = matchMedia('(pointer: coarse)').matches
  const opciones: Opciones = { geo, edificios: await hay('edificios'), relieve: await hay('relieve'), foto: false }
  let tresD = true
  const inclinacion = () => (tresD ? (movil.matches ? 45 : 55) : 0)

  const rasgos = new Map(geo.features.map((f) => [f.id as number, f]))
  const centros = new Map(geo.features.map((f) => [f.id as number, centro(f.geometry)]))

  const map = new maplibregl.Map({
    container: contenedor,
    style: estilo(modo, opciones),
    bounds: CIUDAD,
    maxBounds: LIMITES,
    minZoom: 8.5,
    maxZoom: 18,
    maxPitch: 70,
    attributionControl: false,
    pixelRatio: Math.min(devicePixelRatio, 2),
    canvasContextAttributes: { antialias: !tactil && !movil.matches },
    fadeDuration: quieto ? 0 : 200,
  })
  ponerFlecha(map)
  map.addControl(new maplibregl.AttributionControl({ compact: movil.matches }), 'bottom-left')
  if (movil.matches) map.once('idle', () => contenedor.querySelector('.maplibregl-ctrl-attrib')?.classList.remove('maplibregl-compact-show'))
  map.getCanvas().setAttribute('aria-label', 'Mapa de Hermosillo. Usa el buscador para elegir una colonia.')

  // ---------- Cámara ----------

  /** Deja libre lo que tapan los paneles. */
  function huecos(): maplibregl.PaddingOptions {
    const caja = (s: string) => document.querySelector(s)?.getBoundingClientRect()
    const arriba = (caja('.barra')?.bottom ?? 0) + 8
    const abajo = innerHeight - (caja('[data-abajo]')?.top ?? innerHeight) + 8
    const derecha = movil.matches ? 8 : innerWidth - (caja('.lateral')?.left ?? innerWidth) + 8
    const izquierda = movil.matches ? 8 : (caja('.controles')?.right ?? 0) + 8
    return { top: arriba, bottom: Math.min(abajo, innerHeight * 0.6), left: izquierda, right: derecha }
  }

  function vistaCiudad(): maplibregl.CameraOptions {
    map.setPadding(huecos())
    const c = map.cameraForBounds(CIUDAD)
    // La inclinación aplasta el recuadro y la mancha urbana no lo llena: hay que acercarse más.
    let zoom = (c?.zoom ?? 10) + (movil.matches ? 0.75 : 1.1)
    // En un teléfono bajo manda el ancho: la mancha urbana (unos 0.19 grados) no debe quedar diminuta.
    if (movil.matches) zoom = Math.max(zoom, Math.log2((innerWidth * 360) / (512 * 0.19)))
    return { center: c?.center, zoom, pitch: inclinacion(), bearing: 0 }
  }

  function mover(camara: maplibregl.CameraOptions, duracion = 1100) {
    map.easeTo({ ...camara, duration: quieto ? 0 : duracion })
  }

  // ---------- Carga y colores ----------

  await new Promise<void>((listo) => void map.once('style.load', () => listo()))
  let pintados = new Map<number, number>()

  function estado(id: number, n: number) {
    map.setFeatureState({ source: 'colonias', id }, { n })
    if (opciones.edificios) map.setFeatureState({ source: 'edificios', sourceLayer: 'edificios', id }, { n })
  }

  /** Solo toca las colonias que cambian. */
  function pintar(conteos: Map<number, number>) {
    const cambios: number[] = []
    for (const id of pintados.keys()) if (!conteos.has(id)) (estado(id, 0), cambios.push(id))
    for (const [id, n] of conteos) if (id && pintados.get(id) !== n) (estado(id, n), cambios.push(id))
    pintados = conteos
    levantar(cambios)
  }

  // ---------- Bloques que suben y bajan ----------

  const altos = new Map<number, number>()
  const subiendo = new Map<number, { de: number; a: number; t0: number }>()
  let cuadroBloques = 0

  function ponerAlto(id: number, alto: number) {
    altos.set(id, alto)
    map.setFeatureState({ source: 'colonias', id }, { alto })
  }

  function levantar(ids: number[]) {
    const t0 = performance.now()
    for (const id of ids) subiendo.set(id, { de: altos.get(id) ?? 0, a: pintados.get(id) ?? 0, t0 })
    cancelAnimationFrame(cuadroBloques)
    const paso = (t: number) => {
      for (const [id, s] of subiendo) {
        const p = quieto ? 1 : Math.min(Math.max((t - s.t0) / 350, 0), 1)
        ponerAlto(id, s.de + (s.a - s.de) * (1 - (1 - p) ** 3))
        if (p === 1) subiendo.delete(id)
      }
      // Cada cuadro solo se mueven los pines puestos; reacomodarlos todos cuesta más.
      for (const [id, m] of pines) m.setOffset([0, -techo(id)])
      if (subiendo.size) cuadroBloques = requestAnimationFrame(paso)
      else reacomodar()
    }
    paso(t0)
  }

  const conCalor = () => !!opciones.calor?.visible
  const bloques = () => tresD && !conCalor() && map.getZoom() < HUNDIR[1]
  let avisado: boolean | undefined
  function avisar() {
    if (bloques() !== avisado) alBloques((avisado = bloques()))
  }

  /** Píxeles que hay que subir algo para que quede sobre el techo del bloque. */
  function techo(id: number) {
    if (!bloques()) return 0
    const metros = (altos.get(id) ?? 0) * METROS * Math.min((HUNDIR[1] - map.getZoom()) / (HUNDIR[1] - HUNDIR[0]), 1)
    if (!metros) return 0
    const [lng, lat] = centros.get(id)!
    // Escala local: 200 m hacia la derecha de la pantalla, para respetar la perspectiva.
    const rumbo = (map.getBearing() * Math.PI) / 180
    const a = map.project([lng, lat])
    const b = map.project([lng + (200 * Math.cos(rumbo)) / (111320 * Math.cos((lat * Math.PI) / 180)), lat - (200 * Math.sin(rumbo)) / 110574])
    return (metros * Math.hypot(b.x - a.x, b.y - a.y) * Math.sin((map.getPitch() * Math.PI) / 180)) / 200
  }

  function terreno() {
    // El relieve en volumen cuesta cuadros: en celular basta el sombreado.
    const si = opciones.relieve && tresD && !movil.matches && !tactil
    map.setTerrain(si ? { source: 'terreno', exaggeration: 1 } : null)
  }
  terreno()

  // ---------- Edificios que crecen ----------

  let factor = 0
  let cuadro = 0
  function crecer(hasta: number) {
    cancelAnimationFrame(cuadro)
    if (!opciones.edificios) return
    const desde = factor
    const t0 = performance.now()
    const paso = (t: number) => {
      const p = quieto ? 1 : Math.min(Math.max((t - t0) / 900, 0), 1)
      factor = desde + (hasta - desde) * (1 - (1 - p) ** 3)
      map.setPaintProperty('edificios', 'fill-extrusion-height', altura(factor))
      if (p < 1) cuadro = requestAnimationFrame(paso)
      else if (!hasta) ver3D()
    }
    paso(t0)
  }

  function ver3D() {
    map.setLayoutProperty('bloques', 'visibility', tresD && !conCalor() ? 'visible' : 'none')
    avisar()
    if (!opciones.edificios) return
    map.setLayoutProperty('edificios', 'visibility', tresD ? 'visible' : 'none')
    map.setLayoutProperty('edificios-plano', 'visibility', tresD ? 'none' : 'visible')
  }

  if (opciones.edificios) {
    map.setPaintProperty('edificios', 'fill-extrusion-height', altura(0))
    // Crecen la primera vez que se ven de cerca.
    const alAcercar = () => {
      if (map.getZoom() < 11) return
      map.off('zoom', alAcercar)
      crecer(1)
    }
    map.on('zoom', alAcercar)
    alAcercar()
  }

  // ---------- Pines y pulsos ----------

  let candidatos: Pin[] = []
  let elegida: number | null = null
  const pines = new Map<number, maplibregl.Marker>()
  const libres: maplibregl.Marker[] = []

  function crearPin() {
    const el = document.createElement('button')
    el.type = 'button'
    el.className = 'pin'
    el.innerHTML = '<span class="pildora"><span></span><b></b></span><i></i>'
    el.addEventListener('click', (e) => {
      e.stopPropagation()
      alTocar(Number(el.dataset.id))
    })
    return new maplibregl.Marker({ element: el, anchor: 'bottom' }).setLngLat([0, 0])
  }

  function quitar(id: number) {
    const m = pines.get(id)!
    m.remove()
    pines.delete(id)
    libres.push(m)
  }

  const chocan = (a: DOMRect, b: DOMRect) => a.left < b.right + 6 && a.right > b.left - 6 && a.top < b.bottom + 4 && a.bottom > b.top - 4
  const anchos = new Map<string, number>()
  const medidor = document.createElement('canvas').getContext('2d')!

  function anchoPin({ nombre, n }: Pin) {
    const clave = `${nombre}|${n}`
    let w = anchos.get(clave)
    if (w === undefined) {
      medidor.font = '600 13px "Mona Sans Variable", system-ui'
      w = medidor.measureText(`${nombre}${n}`).width + 40
      anchos.set(clave, w)
    }
    return w
  }

  /** La mayor primero: cada pin entra solo si no se encima con otro ni queda bajo un panel. */
  function acomodar() {
    const ocupado = [...document.querySelectorAll('[data-panel]')].map((e) => e.getBoundingClientRect())
    const marco = contenedor.getBoundingClientRect()
    // Los pines cuentan llamadas: con el calor a la vista no sale ninguno.
    const maximo = conCalor() ? 0 : movil.matches ? 3 : 6
    const caben: Pin[] = []
    const lista = [...candidatos].sort((a, b) => Number(b.id === elegida) - Number(a.id === elegida))
    for (const pin of lista) {
      if (caben.length === maximo) break
      const p = map.project(centros.get(pin.id)!)
      const w = anchoPin(pin)
      const r = new DOMRect(p.x - w / 2 + marco.left, p.y - techo(pin.id) - 44 + marco.top, w, 44)
      if (r.left < 4 || r.right > innerWidth - 4 || r.top < 4 || r.bottom > innerHeight - 4) continue
      if (ocupado.some((o) => chocan(r, o))) continue
      ocupado.push(r)
      caben.push(pin)
    }
    const quedan = new Set(caben.map((p) => p.id))
    for (const id of [...pines.keys()]) if (!quedan.has(id)) quitar(id)
    const mayor = candidatos[0]?.id
    for (const pin of caben) {
      let m = pines.get(pin.id)
      const nuevo = !m
      m ??= libres.pop() ?? crearPin()
      const el = m.getElement()
      el.dataset.id = String(pin.id)
      el.classList.toggle('mayor', pin.id === mayor)
      el.classList.toggle('activo', pin.id === elegida)
      el.setAttribute('aria-label', `${pin.nombre}: ${llamadas(pin.n)}`)
      const [nombre, cuenta] = el.firstElementChild!.children
      nombre.textContent = pin.nombre
      cuenta.textContent = String(pin.n)
      m.setOffset([0, -techo(pin.id)])
      if (nuevo) {
        m.setLngLat(centros.get(pin.id)!).addTo(map)
        pines.set(pin.id, m)
      }
    }
  }

  let pendiente = 0
  const reacomodar = () => (pendiente ||= requestAnimationFrame(() => ((pendiente = 0), acomodar())))
  map.on('move', reacomodar)
  map.on('zoom', avisar)
  map.on('idle', reacomodar)

  const ondas: maplibregl.Marker[] = []
  let turno = 0
  function pulso(ids: number[]) {
    if (quieto || conCalor()) return
    for (const id of ids.slice(0, 16)) {
      let m = ondas[turno]
      if (!m) {
        const el = document.createElement('div')
        el.className = 'onda'
        el.append(document.createElement('i'))
        m = ondas[turno] = new maplibregl.Marker({ element: el })
      }
      turno = (turno + 1) % 16
      // El pulso sale donde va a quedar el techo.
      const actual = altos.get(id)
      altos.set(id, pintados.get(id) ?? 0)
      m.setLngLat(centros.get(id)!).setOffset([0, -techo(id)]).addTo(map)
      altos.set(id, actual ?? 0)
      const anillo = m.getElement().firstElementChild as HTMLElement
      anillo.getAnimations().forEach((a) => a.cancel())
      anillo.animate(
        [{ transform: 'scale(.25)', opacity: 1 }, { transform: 'scale(1)', opacity: 0 }],
        { duration: 850, easing: 'ease-out', fill: 'forwards' },
      )
    }
  }

  // ---------- Toques ----------

  const capas = () => ['colonias', ...(bloques() ? ['bloques'] : []), ...(opciones.edificios ? [tresD ? 'edificios' : 'edificios-plano'] : [])]
  function tocada(punto: maplibregl.Point): number | null {
    for (const f of map.queryRenderedFeatures(punto, { layers: capas() })) {
      const id = Number(f.id ?? 0)
      if (rasgos.has(id)) return id
    }
    return null
  }
  map.on('click', (e) => alTocar(tocada(e.point)))
  if (!tactil) map.on('mousemove', (e) => !map.isMoving() && (map.getCanvas().style.cursor = tocada(e.point) === null ? '' : 'pointer'))

  function seleccionar(id: number | null) {
    const cambia = id !== elegida
    elegida = id
    for (const capa of ['elegida', 'elegida-borde']) map.setFilter(capa, ['==', ['id'], id ?? -1])
    reacomodar()
    const f = id === null ? undefined : rasgos.get(id)
    if (!cambia || !f) return
    const b = new maplibregl.LngLatBounds()
    for (const anillo of (f.geometry.type === 'Polygon' ? f.geometry.coordinates : f.geometry.coordinates.flat()) as [number, number][][])
      for (const p of anillo) b.extend(p)
    // Se espera un cuadro para medir el panel ya con la colonia.
    requestAnimationFrame(() => {
      map.setPadding(huecos())
      const c = map.cameraForBounds(b, { padding: 40 })
      mover({ center: centros.get(id!), zoom: Math.min(Math.max(c?.zoom ?? 14, HUNDIR[1] + 0.1), 15.3), pitch: inclinacion(), bearing: map.getBearing() }, 1300)
    })
  }

  // ---------- Entrada ----------

  function entrar() {
    const vista = vistaCiudad()
    if (quieto) return map.jumpTo(vista)
    map.jumpTo({ ...vista, zoom: vista.zoom! - 0.6, pitch: 15, bearing: -14 })
    mover(vista, 2200)
  }
  entrar()
  avisar()

  const alCambiarTamano = () => {
    map.setPadding(huecos())
    reacomodar()
  }
  addEventListener('resize', alCambiarTamano)

  return {
    pintar,
    pulso,
    seleccionar,
    pines(lista: Pin[]) {
      candidatos = lista
      reacomodar()
    },
    modo(nuevo: Modo) {
      if (nuevo === modo) return
      modo = nuevo
      aplicar()
    },
    foto(si: boolean) {
      if (si === opciones.foto) return
      opciones.foto = si
      aplicar()
    },
    arroyos(si: boolean) {
      if (si === !!opciones.arroyos) return
      opciones.arroyos = si
      aplicar()
    },
    calor(datos: Calor | null) {
      if (!!datos === conCalor()) return
      if (datos) opciones.calor = { esquinas: datos.esquinas, visible: true }
      else opciones.calor!.visible = false
      aplicar()
      reacomodar()
    },
    tresD(si: boolean) {
      // Sin cambio no se toca la cámara: cortaría el vuelo de entrada.
      if (si === tresD) return
      tresD = si
      map.dragRotate[si ? 'enable' : 'disable']()
      map.touchPitch[si ? 'enable' : 'disable']()
      terreno()
      ver3D()
      if (si) {
        altos.clear()
        levantar([...pintados.keys()])
      }
      mover({ pitch: inclinacion(), bearing: si ? map.getBearing() : 0 }, 800)
      crecer(si ? 1 : 0)
    },
    acercar: (d: number) => mover({ zoom: map.getZoom() + d }, 300),
    ciudad: () => mover(vistaCiudad(), 1300),
    destruir() {
      removeEventListener('resize', alCambiarTamano)
      cancelAnimationFrame(cuadro)
      cancelAnimationFrame(cuadroBloques)
      cancelAnimationFrame(pendiente)
      map.remove()
    },
  }

  /** Día, noche o foto: se comparan los estilos y se cambia solo lo distinto, sin perder los colores. */
  function aplicar() {
    map.setStyle(estilo(modo, opciones), { diff: true })
    for (const capa of ['elegida', 'elegida-borde']) map.setFilter(capa, ['==', ['id'], elegida ?? -1])
    if (opciones.edificios) {
      map.setPaintProperty('edificios', 'fill-extrusion-height', altura(factor))
    }
    ver3D()
    terreno()
  }
}

export type Mapa = Awaited<ReturnType<typeof crearMapa>>

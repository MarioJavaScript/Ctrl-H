/** Vidrio con lente (del prototipo): una capa aparte dobla el mapa en la orilla. Sin soporte queda un blur ligero. */
const REDUCE = 3
/** Ancho de la orilla que dobla y cuánto dobla. */
const CANTO = 44
const FUERZA = 3
const SVG = 'http://www.w3.org/2000/svg'
let cuantas = 0

/** Mapa de desplazamiento: rojo mueve en X, verde en Y; azul marca el centro, donde va el blur. */
function desplazamiento(w: number, h: number, r: number, canto: number) {
  const redondo = (px: number, py: number, r: number) => {
    const qx = Math.abs(px) - w / 2 + r
    const qy = Math.abs(py) - h / 2 + r
    const ex = Math.max(qx, 0)
    const ey = Math.max(qy, 0)
    const e = Math.hypot(ex, ey)
    return [r - e - Math.min(Math.max(qx, qy), 0), e ? ex / e : +(qx > qy), e ? ey / e : +(qx <= qy)]
  }
  const c = Object.assign(document.createElement('canvas'), { width: Math.round(w / REDUCE), height: Math.round(h / REDUCE) })
  const x = c.getContext('2d')!
  const img = x.createImageData(c.width, c.height)
  const entre = (v: number) => Math.max(0, Math.min(v, 1))
  for (let j = 0, o = 0; j < c.height; j++)
    for (let i = 0; i < c.width; i++, o += 4) {
      const px = ((i + 0.5) / c.width - 0.5) * w
      const py = ((j + 0.5) / c.height - 0.5) * h
      const [dentro] = redondo(px, py, r)
      const [, nx, ny] = redondo(px, py, canto)
      // Bisel circular, como la orilla de un vidrio grueso: dobla poco adentro y mucho justo en el borde.
      const f = (1 - Math.sqrt(1 - entre(1 - dentro / canto) ** 2)) * 127
      img.data.set([128 - Math.sign(px) * nx * f, 128 - Math.sign(py) * ny * f, entre((dentro / canto) * 2.2 - 0.7) * 255, 255], o)
    }
  x.putImageData(img, 0, 0)
  return c.toDataURL()
}

// El desenfoque del centro va sobre lo ya doblado: así no hay imagen doble donde se juntan.
const filtro = (w: number, h: number, url: string, fuerza: number) => `
  <feImage href="${url}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="mapa"/>
  <feGaussianBlur in="SourceGraphic" stdDeviation="0.8" result="previo"/>
  <feDisplacementMap in="previo" in2="mapa" scale="${fuerza}" xChannelSelector="R" yChannelSelector="G" result="doblado"/>
  <feGaussianBlur in="doblado" stdDeviation="3" result="suave"/>
  <feColorMatrix in="mapa" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0" result="centro"/>
  <feComposite in="suave" in2="centro" operator="in" result="medio"/>
  <feMerge><feMergeNode in="doblado"/><feMergeNode in="medio"/></feMerge>`

export function lente(el: HTMLElement) {
  const capa = document.createElement('i')
  capa.className = 'lente'
  capa.setAttribute('aria-hidden', 'true')
  el.prepend(capa)
  // Solo Chromium aplica filtros SVG al fondo; al tacto no vale lo que cuesta.
  if (!/Chrom(e|ium)\//.test(navigator.userAgent) || matchMedia('(pointer: coarse)').matches) return () => capa.remove()
  const svg = document.createElementNS(SVG, 'svg')
  svg.setAttribute('width', '0')
  svg.setAttribute('height', '0')
  svg.style.position = 'absolute'
  document.body.append(svg)
  let espera: ReturnType<typeof setTimeout> | undefined
  let vuelta = 0
  let medida = ''

  async function rehacer() {
    const w = capa.offsetWidth
    const h = capa.offsetHeight
    const mia = ++vuelta
    if (!w || !h || medida === `${w}x${h}`) return
    const r = Math.min(parseFloat(getComputedStyle(el).borderTopLeftRadius), w / 2, h / 2)
    const canto = Math.min(CANTO, w / 2, h / 2)
    const url = desplazamiento(w, h, r, canto)
    // El filtro anterior sigue puesto hasta que el mapa nuevo está listo: así no parpadea.
    await Object.assign(new Image(), { src: url }).decode()
    if (mia !== vuelta) return
    medida = `${w}x${h}`
    const nuevo = document.createElementNS(SVG, 'filter')
    const id = `lente-${cuantas++}`
    for (const [k, v] of Object.entries({ id, x: 0, y: 0, width: w, height: h, filterUnits: 'userSpaceOnUse', primitiveUnits: 'userSpaceOnUse', 'color-interpolation-filters': 'sRGB' }))
      nuevo.setAttribute(k, String(v))
    nuevo.innerHTML = filtro(w, h, url, canto * FUERZA)
    svg.append(nuevo)
    capa.style.backdropFilter = `url(#${id}) saturate(1.3)`
    requestAnimationFrame(() => requestAnimationFrame(() => [...svg.children].slice(0, -1).forEach((viejo) => viejo.remove())))
  }

  const vigila = new ResizeObserver(() => {
    clearTimeout(espera)
    // La primera vez sin espera.
    espera = setTimeout(rehacer, medida ? 120 : 0)
  })
  vigila.observe(capa)
  return () => {
    vuelta++
    vigila.disconnect()
    clearTimeout(espera)
    svg.remove()
    capa.remove()
  }
}

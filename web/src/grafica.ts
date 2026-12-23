/** uPlot dentro de una caja: sigue su tamaño y se rehace cuando cambian los datos o el modo. */
import uPlot from 'uplot'
import 'uplot/dist/uPlot.min.css'

export const color = (nombre: string) => getComputedStyle(document.documentElement).getPropertyValue(nombre).trim()

export function grafica(crear: () => { opciones: Omit<uPlot.Options, 'width' | 'height'>; datos: uPlot.AlignedData }) {
  return (caja: HTMLElement) => {
    const { opciones, datos } = crear()
    const medida = () => ({ width: caja.clientWidth || 1, height: caja.clientHeight || 1 })
    const u = new uPlot({ ...opciones, ...medida() }, datos, caja)
    const observador = new ResizeObserver(() => u.setSize(medida()))
    observador.observe(caja)
    return () => {
      observador.disconnect()
      u.destroy()
    }
  }
}

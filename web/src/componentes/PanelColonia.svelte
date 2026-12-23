<script lang="ts">
  import { fechaLarga, rangoHora, llamadas, textoHoras, textoNormal } from '../calculo'
  import { actual, app, derivado } from '../estado.svelte'
  import Icono from './Icono.svelte'
  import Tipos from './Tipos.svelte'

  const colonia = $derived(derivado.nombres.get(app.seleccion!))
  const datos = $derived(derivado.porColonia.get(app.seleccion!))
  const mayor = $derived(Math.max(1, ...(datos?.horas ?? [])))
</script>

<section class="panel colonia" aria-label="Colonia">
  <div class="titulo">
    <div>
      <h2>{colonia?.nombre}</h2>
      <p class="nota">{colonia?.zona ? `Zona: ${colonia.zona}. ` : ''}{fechaLarga(app.fecha)}</p>
    </div>
    <button type="button" class="redondo" aria-label="Cerrar la colonia" onclick={() => (app.seleccion = null)}><Icono nombre="cerrar" /></button>
  </div>

  {#if !actual.tormenta}
    <div class="esqueleto" aria-label="Cargando la tormenta"><i></i><i></i></div>
  {:else if !datos}
    <p class="estado">Sin llamadas de tormenta este día.</p>
  {:else}
    <div class="cifra">
      <span class="num">{datos.total}</span>
      <p>
        {datos.total === 1 ? 'llamada' : 'llamadas'} de tormenta
        {#if datos.veces !== null && datos.veces >= 2}
          <strong>{Math.round(datos.veces).toLocaleString('es-MX')} veces su día normal</strong>
        {/if}
      </p>
    </div>
    <p class="normal">{textoNormal(datos)}</p>
    <p class="pico">{textoHoras(datos.horas)}</p>
    <div>
      <div class="barritas" role="img" aria-label="Llamadas de la colonia por hora">
        {#each datos.horas as n, h (h)}
          <i class={{ ahora: h === app.hora, vacia: !n }} style:height="{n ? (n / mayor) * 100 : 0}%" title="{rangoHora(h)}: {llamadas(n)}"></i>
        {/each}
      </div>
      <div class="ejes" aria-hidden="true"><span>0:00</span><span>12:00</span><span>23:00</span></div>
    </div>
    <Tipos valores={datos.tipos} />
  {/if}
</section>

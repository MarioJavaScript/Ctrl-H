<script lang="ts">
  import Icono from './Icono.svelte'

  let { maximo = 0 }: { maximo?: number } = $props()
</script>

<ul class="clave-lluvia" aria-label="Cómo leer la lluvia">
  <li><i class="estimado"></i>Estimada{maximo ? ` (máx. ${maximo.toLocaleString('es-MX')} mm)` : ''}</li>
  <li class="llovio"><Icono nombre="gota" />Aeropuerto: llovió</li>
  <li><i class="seca"></i>no</li>
  <li><i class="sin-reporte"></i>sin reporte</li>
</ul>

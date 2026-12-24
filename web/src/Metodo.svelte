<script lang="ts">
  import { pedir, type Indicador, type Meta } from './api'
  import { cifra, fechaLarga } from './calculo'

  const meta = pedir<Meta & { total: number }>('/api/meta')
  const contexto = pedir<Indicador[]>('/api/contexto')
</script>

<main class="metodo">
  <a class="volver" href="/">Volver al mapa</a>
  <h1>Fuentes y método</h1>
  <p class="entrada">
    Ctrl-H junta datos públicos para ver qué colonias de Hermosillo llaman al 911 cuando hay tormenta. Son llamadas, no hechos confirmados: varias
    personas pueden llamar por lo mismo y hay problemas por los que nadie llama.
  </p>

  <section>
    <h2>Las llamadas</h2>
    {#await meta then m}
      <p>{m.total.toLocaleString('es-MX')} llamadas al 911, del {fechaLarga(m.desde)} al {fechaLarga(m.hasta)}.</p>
    {:catch}{/await}
    <ul>
      <li>
        <b>El origen no está confirmado.</b> El archivo lo subió una persona a Hugging Face en noviembre de 2025, sin documentación. No lo hemos
        cotejado con la autoridad que recibe las llamadas.
      </li>
      <li>
        <b>Llamadas de tormenta</b> es la suma de cuatro tipos de reporte: árbol caído o por caer, cables colgando, fallas de semáforo e
        inundaciones. Un semáforo también falla sin lluvia.
      </li>
      <li><b>Un día normal</b> es el promedio diario de esas llamadas en el mismo año, sin contar el día que estás viendo.</li>
      <li>
        <b>Llamadas repetidas.</b> Cerca del 3% de las filas son idénticas a otra. Se conservan, porque pueden ser varias personas llamando por lo
        mismo.
      </li>
      <li><b>Cambio de catálogo.</b> En septiembre de 2025 cambiaron los tipos de reporte. Para promedios entre años se usa hasta agosto de 2025.</li>
    </ul>
  </section>

  <section>
    <h2>Las colonias</h2>
    <p>
      El 911 escribe los nombres de colonia de muchas maneras. Los unimos con los límites de INEGI cuando el nombre coincide o cuando una persona aprobó
      la pareja. Así, 81 de cada 100 llamadas con colonia tienen lugar en el mapa. Las demás cuentan en el total de la ciudad, y cada tormenta
      dice cuántas son.
    </p>
    <p>No hay ajuste por población: una colonia grande puede tener más llamadas solo porque vive más gente en ella.</p>
  </section>

  <section>
    <h2>Privacidad</h2>
    <p>
      Violencia, urgencias médicas y salud mental no se publican por día ni por hora en una colonia. Solo salen por mes completo, y si hubo de 1 a 4
      llamadas se responde que el dato está oculto. El servidor aplica la regla, así que tampoco se puede saltar pidiendo los datos directo.
    </p>
  </section>

  <section>
    <h2>La lluvia</h2>
    <ul>
      <li>
        <b>Milímetros por hora:</b> los estima un modelo de Open-Meteo. Es un solo valor para toda la ciudad, no por colonia, y con las tormentas
        cortas de verano a veces falla la hora o no las ve.
      </li>
      <li>
        <b>Reportes del aeropuerto:</b> lo que se observó ahí, hora por hora. Son más confiables para saber cuándo empezó, pero es un solo punto:
        puede llover en otra zona y no en el aeropuerto. Algunas horas no tienen reporte y así se muestran.
      </li>
      <li>
        <b>Cuánto tardan en subir las llamadas:</b> se promedian los inicios de lluvia en el aeropuerto que llegaron después de 12 horas secas, y se
        comparan con lo usual a esa hora en ese mes.
      </li>
      <li>Que la lluvia y las llamadas suban juntas no prueba que una cause la otra.</li>
    </ul>
  </section>

  <section>
    <h2>El mapa</h2>
    <ul>
      <li>
        <b>Bloques:</b> vista de lejos, cada colonia se levanta según sus llamadas. Esa altura no es de edificios. Al acercarte, los bloques bajan y
        quedan los edificios.
      </li>
      <li>
        <b>Edificios:</b> 212,941 contornos que Microsoft detectó en imágenes de Bing Maps. La altura es una estimación de Google con imágenes de satélite
        de 2023; al 1% que no tiene se le dibujan 3 metros. Puede haber edificios que faltan, sobran o ya cambiaron. Bahía de Kino y el Poblado Miguel
        Alemán no tienen edificios en estos datos.
      </li>
      <li>
        <b>Arroyos:</b> cauces de la Red Hidrográfica de INEGI, escala 1:50 000. La flecha sigue el sentido del agua que documenta INEGI; lo
        comparamos con el relieve y coincide en 95% de los tramos con desnivel claro. Que aparezca un cauce no quiere decir que lleve agua.
      </li>
    </ul>
  </section>

  <section>
    <h2>El calor</h2>
    <p>
      Es la temperatura de la superficie de noche que mide el satélite MODIS Terra, en celdas de cerca de 1 km y en compuestos de 8 días. Es la del
      suelo y los techos, no la del aire. Se eligió, entre los compuestos de junio a agosto de 2025, el que tiene más celdas medidas, y el más reciente
      si empatan. No es un pronóstico ni describe el día de una tormenta.
    </p>
  </section>

  <section>
    <h2>Indicadores de contexto</h2>
    <p>No existen por colonia y no explican las llamadas al 911.</p>
    {#await contexto}
      <p>Cargando los indicadores.</p>
    {:then lista}
      <ul>
        {#each lista as i (i.id)}
          <li>
            <b>{i.nombre}:</b> {cifra(i.valor)} {i.unidad}. {i.lugar}, {i.anio}.
            <small><a href={i.url} target="_blank" rel="noreferrer">{i.fuente}</a></small>
          </li>
        {/each}
      </ul>
    {:catch}
      <p>No se pudieron cargar los indicadores. Recarga la página para intentar de nuevo.</p>
    {/await}
  </section>

  <section>
    <h2>Fuentes</h2>
    {#await meta}
      <p>Cargando la lista de fuentes.</p>
    {:then m}
      <dl>
        {#each m.fuentes as f (f.dato)}
          <div>
            <dt>{f.dato}</dt>
            <dd><a href={f.url} target="_blank" rel="noreferrer">{f.fuente}</a><small>{f.licencia}</small></dd>
          </div>
        {/each}
      </dl>
    {:catch}
      <p>No se pudo cargar la lista de fuentes. Recarga la página para intentar de nuevo.</p>
    {/await}
  </section>
</main>

<style>
  :global(html.documento),
  :global(html.documento :is(body, #app, main)) { height: auto; overflow: visible; }
  .metodo { max-width: 70ch; margin: 0 auto; padding: max(28px, env(safe-area-inset-top)) 22px 72px; font-size: 16px; line-height: 1.55; }
  h1 { margin: 26px 0 14px; font-size: clamp(38px, 9vw, 60px); font-weight: 300; font-stretch: 108%; letter-spacing: -.03em; line-height: 1; }
  h2 { margin-bottom: 8px; font-size: 21px; letter-spacing: -.01em; }
  .entrada { font-size: 19px; line-height: 1.5; }
  section { margin-top: 38px; }
  p + p, ul { margin-top: 10px; }
  li { position: relative; padding-left: 18px; }
  li + li { margin-top: 9px; }
  li::before { content: ''; position: absolute; left: 0; top: .62em; width: 7px; height: 7px; border-radius: 3px; background: var(--acento); }
  a { color: var(--acento); text-underline-offset: 3px; overflow-wrap: anywhere; }
  .volver { display: inline-flex; align-items: center; min-height: 44px; padding: 0 18px; border-radius: 22px; background: var(--acento); color: var(--sobre); font-size: 15px; font-weight: 600; text-decoration: none; }
  dl > div { display: grid; grid-template-columns: 11ch 1fr; gap: 4px 18px; padding: 11px 0; border-top: 1px solid var(--filo); }
  dt { font-weight: 600; }
  dd { margin: 0; }
  small { display: block; color: var(--tinta2); font-size: 14px; }
  @media (max-width: 560px) { dl > div { grid-template-columns: 1fr; } }
</style>

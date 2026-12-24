<script lang="ts" module>
  const TRAZOS = {
    lupa: 'M11 4.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM16 16l4 4',
    sol: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M5.6 18.4 7 17M17 7l1.4-1.4',
    luna: 'M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z',
    anterior: 'M14.5 5.5 8 12l6.5 6.5',
    siguiente: 'M9.5 5.5 16 12l-6.5 6.5',
    abajo: 'M5.5 9 12 15.5 18.5 9',
    reproducir: 'M8 5.5v13l11-6.500z',
    pausa: 'M8.500 5.500v13M15.500 5.500v13',
    mas: 'M12 5v14M5 12h14',
    menos: 'M5 12h14',
    ciudad: 'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5M12 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4z',
    foto: 'M4 7h3.500l1.500-2.500h6L16.500 7H20v12H4zM12 9.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z',
    arroyo: 'M3 7c3-3 6 3 9 0s6-3 9 0M3 13c3-3 6 3 9 0s6-3 9 0M10 16.500l4 2.500-4 2.500',
    cerrar: 'M6 6l12 12M18 6 6 18',
    calor: 'M12 3.500a2 2 0 0 0-2 2v8.500a4 4 0 1 0 4 0V5.500a2 2 0 0 0-2-2zM12 10v7.500M17 6h3M17 9.500h2',
    contexto: 'M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3.500 19c0-3.300 2.500-5 5.500-5s5.500 1.700 5.500 5M16 11a2.500 2.500 0 1 0 0-5M17 14c2.200.400 3.500 2 3.500 4.500',
    gota: 'M12 3c3.500 4.500 6.500 8 6.500 11.500a6.500 6.500 0 0 1-13 0C5.500 11 8.500 7.500 12 3z',
    aviso: 'M12 3.500a8.500 8.500 0 1 0 0 17 8.500 8.500 0 0 0 0-17zM12 11v5.500M12 7.500h.01',
  }
</script>

<script lang="ts">
  let { nombre }: { nombre: keyof typeof TRAZOS } = $props()
</script>

<svg class={['ico', (nombre === 'reproducir' || nombre === 'gota') && 'lleno']} viewBox="0 0 24 24" aria-hidden="true"><path d={TRAZOS[nombre]} /></svg>

<script lang="ts">
  // Traços do mockup (lucide). Sempre decorativo: o texto ao lado diz o que é.
  const PATHS = {
    check: "M20 6 9 17l-5-5",
    relogio: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2",
    lapis: "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z",
    pular: "m6 17 5-5-5-5M13 17l5-5-5-5",
    decidido: "m9 11 3 3 8-8M20 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11",
    lua: "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z",
    sol: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4",
    enviar: "M22 2 11 13M22 2 15 22l-4-9-9-4Z",
    externo: "M15 3h6v6M10 14 21 3M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6",
    ampliar: "M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7",
    menu: "M3 12h18M3 6h18M3 18h18",
    x: "M18 6 6 18M6 6l12 12",
    esq: "m15 18-6-6 6-6",
    dir: "m9 18 6-6-6-6",
    tracejado: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
    teclado: "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10",
    alerta: "M12 8v5M12 16.5v.5M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z",
    comentario: "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z",
    riscar: "M16 4H9a3 3 0 0 0-2.83 4M14 12a4 4 0 0 1 0 8H6M4 12h16",
    regiao: "M5 3a2 2 0 0 0-2 2M19 3a2 2 0 0 1 2 2M21 19a2 2 0 0 1-2 2M5 21a2 2 0 0 1-2-2M9 3h1M9 21h1M14 3h1M14 21h1M3 9v1M21 9v1M3 14v1M21 14v1",
    lixeira: "M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2",
    rotulo: "M12.6 2.6A2 2 0 0 0 11.2 2H4a2 2 0 0 0-2 2v7.2a2 2 0 0 0 .6 1.4l8.7 8.7a2.4 2.4 0 0 0 3.4 0l6.6-6.6a2.4 2.4 0 0 0 0-3.4zM7.5 7.5h.01",
  } as const;
  let { name, size = 16, traco = 2 }: { name: keyof typeof PATHS; size?: number; traco?: number } = $props();
</script>

<svg class="i" class:dash={name === "tracejado"} width={size} height={size} style:stroke-width={traco} viewBox="0 0 24 24" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>

<style>
  .i { width: auto; height: auto; }
  .dash { stroke-dasharray: 3 3; }
</style>

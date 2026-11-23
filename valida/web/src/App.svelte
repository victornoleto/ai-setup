<script lang="ts">
  import { api } from "./lib/api";
  import { criarEstado } from "./lib/estado.svelte";

  const estado = criarEstado(api);
  estado.carregar();
</script>

<h1>{estado.titulo}</h1>

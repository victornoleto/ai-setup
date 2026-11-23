<script lang="ts">
  import Progresso from "./Progresso.svelte";
  import GrupoFaixa from "./GrupoFaixa.svelte";
  import LinhaItem from "./LinhaItem.svelte";
  import type { Estado } from "../../lib/estado.svelte";

  let { estado, aoEscolher }: { estado: Estado; aoEscolher?: () => void } = $props();

  const blocos = $derived(
    estado.grupos
      .map((g) => {
        const itens = estado.itens.filter((it) => it.grupo === g.id);
        const feitos = itens.filter((it) => !["espera", "pulado"].includes(estado.estadoDe(it.id))).length;
        return { g, itens, feitos };
      })
      .filter((b) => b.itens.length),
  );

  function escolher(id: string) {
    estado.ir(id);
    aoEscolher?.();
  }
</script>

<Progresso p={estado.progresso} />
<nav aria-label="Itens" class="lista">
  {#each blocos as b (b.g.id)}
    <GrupoFaixa nome={b.g.nome} feitos={b.feitos} total={b.itens.length} />
    {#each b.itens as it (it.id)}
      <LinhaItem item={it} n={estado.indice(it.id) + 1} estado={estado.estadoDe(it.id)} atual={it.id === estado.atualId}
        naoSalvo={estado.naoSalvo.has(it.id)} onclick={() => escolher(it.id)} />
    {/each}
  {/each}
</nav>

<style>
  .lista { flex: 1; min-height: 0; overflow: auto; padding-bottom: 12px; }
</style>

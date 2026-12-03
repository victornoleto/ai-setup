<script lang="ts">
  // Log ou diff em mono. Diff: linha + / − ganha sinal visível, fundo e peso — nunca só cor.
  let { tipo, arquivo, texto, cheio = false }: { tipo: "log" | "diff"; arquivo?: string; texto?: string; cheio?: boolean } = $props();
  let conteudo = $state<string | null>(null);
  let falhou = $state(false);

  $effect(() => {
    if (texto !== undefined) {
      conteudo = texto;
      return;
    }
    conteudo = null;
    falhou = false;
    if (!arquivo) return;
    fetch(`/${arquivo}`)
      .then((r) => (r.ok ? r.text() : Promise.reject()))
      .then((t) => (conteudo = t))
      .catch(() => (falhou = true));
  });

  function classe(l: string): string {
    if (tipo !== "diff") return "";
    if (l.startsWith("+++") || l.startsWith("---") || l.startsWith("diff ")) return "cab";
    if (l.startsWith("@@")) return "hunk";
    if (l.startsWith("+")) return "add";
    if (l.startsWith("-")) return "rem";
    return "";
  }
</script>

{#if falhou}
  <p class="quiet falta">Arquivo não encontrado</p>
{:else if conteudo === null}
  <p class="quiet falta">Carregando…</p>
{:else}
  <pre class:cheio>{#each conteudo.replace(/\n$/, "").split("\n") as l, i (i)}<span class={classe(l)}>{l || " "}</span>{/each}</pre>
{/if}

<style>
  pre { margin: 0; max-height: 200px; overflow: auto; padding: 10px 0; font: 400 0.78rem/1.6 var(--mono); background: var(--page); }
  pre.cheio { max-height: none; height: 100%; }
  span { display: block; padding: 0 12px; white-space: pre; }
  .add { background: var(--sel); font-weight: 500; }
  .rem { text-decoration: line-through; color: var(--quiet); }
  .hunk, .cab { color: var(--quiet); }
  .falta { margin: 0; padding: 10px 12px; font-size: 0.82rem; }
</style>

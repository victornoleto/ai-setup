<script lang="ts">
  // Estado da seção = ícone + palavra + claridade (tabela "Estados" do DESIGN.md). Nunca só cor.
  import Icon from "./Icon.svelte";
  import { SELO } from "../lib/fmt";
  import type { Selo } from "../lib/regras";

  let { estado, curto = false }: { estado: Selo; curto?: boolean } = $props();
  const v = $derived(SELO[estado]);
</script>

<span class="selo {estado}"><Icon name={v.icone} size={13} traco={2.25} />{curto ? v.curto : v.longo}</span>

<style>
  .selo {
    display: inline-flex; align-items: center; gap: 5px; height: 22px; padding: 0 7px; border-radius: var(--r-ctl);
    font-size: 0.75rem; font-weight: 500; line-height: 1; white-space: nowrap; flex: none; border: 1px solid transparent;
  }
  .espera { background: var(--amb-bg); color: var(--amb-tx); border-color: var(--amb-bg); }
  .aprovada { background: var(--pri); color: var(--on-pri); border-color: var(--pri); }
  .mudou { background: var(--paper); color: var(--ink); border-color: var(--ink); }
  .nova { background: var(--sel); color: var(--ink); border: 1px dashed var(--quiet); }
</style>

<script lang="ts">
  // Estado = ícone + palavra + claridade (tabela "Estados" do DESIGN.md). Nunca só cor.
  import Icon from "./Icon.svelte";
  import type { EstadoResposta } from "../lib/tipos";

  let { estado, curto = false }: { estado: EstadoResposta | "espera"; curto?: boolean } = $props();
  const VISUAL = {
    espera: { icone: "relogio", longo: "Espera você", curto: "Espera" },
    aprovado: { icone: "check", longo: "Aprovado", curto: "Aprovado" },
    mudanca: { icone: "lapis", longo: "Mudança pedida", curto: "Mudança" },
    pulado: { icone: "pular", longo: "Pulado", curto: "Pulado" },
    decidido: { icone: "decidido", longo: "Decidido", curto: "Decidido" },
  } as const;
  const v = $derived(VISUAL[estado]);
</script>

<span class="selo {estado}"><Icon name={v.icone} size={13} traco={2.25} />{curto ? v.curto : v.longo}</span>

<style>
  .selo {
    display: inline-flex; align-items: center; gap: 5px; height: 24px; padding: 0 8px; border-radius: var(--r-ctl);
    font-size: 0.78rem; font-weight: 500; line-height: 1; white-space: nowrap; flex: none; border: 1px solid transparent;
  }
  .espera { background: var(--amb-bg); color: var(--amb-tx); border-color: var(--amb-bg); }
  .aprovado { background: var(--pri); color: var(--on-pri); border-color: var(--pri); }
  .mudanca { background: var(--paper); color: var(--ink); border-color: var(--ink); }
  .pulado { background: transparent; color: var(--quiet); border: 1px dashed var(--quiet); }
  .decidido { background: var(--sel); color: var(--ink); border-color: var(--line); }
</style>

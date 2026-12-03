<script lang="ts">
  // Depois do Enviar: o comando já saiu com o JSON. A página fica esperando a rodada seguinte e recarrega sozinha.
  import Icon from "./Icon.svelte";
  import type { Estado } from "../lib/estado.svelte";
  import type { Veredito } from "../lib/tipos";

  let { estado }: { estado: Estado } = $props();
  const FOI: Record<Veredito, string> = { aprovada: "aprovada", mudancas: "com mudanças pedidas", pendente: "pendente" };

  // consulta o servidor até a rodada seguinte abrir; o retorno para a consulta quando a tela sai
  $effect(() => estado.esperarVersao());
</script>

<div class="enviado">
  <div class="caixa" role="status">
    <span class="ok"><Icon name="check" size={24} traco={2.5} /></span>
    <h1>Enviado</h1>
    <p class="espera"><span class="pulso" aria-hidden="true"></span>Esperando a versão nova.</p>
    <p class="quiet">Rodada {estado.rodada} foi como: {FOI[estado.veredito]}.</p>
    <p class="quiet nota">Se a página não voltar, o comando abre outra aba.</p>
  </div>
</div>

<style>
  .enviado { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; padding: 24px; background: var(--paper); }
  .caixa { max-width: 420px; display: flex; flex-direction: column; align-items: center; gap: 10px; text-align: center; }
  .ok { width: 48px; height: 48px; border-radius: 24px; background: var(--pri); color: var(--on-pri); display: flex; align-items: center; justify-content: center; }
  h1 { margin: 0; font-size: 1.375rem; font-weight: 700; letter-spacing: -0.025em; }
  p { margin: 0; }
  .espera { display: inline-flex; align-items: center; gap: 8px; font-weight: 500; }
  .quiet { font-size: 0.875rem; }
  .nota { margin-top: 8px; font-size: 0.8125rem; }
  /* o ponto pulsa enquanto a página consulta o servidor */
  .pulso { width: 8px; height: 8px; border-radius: 4px; background: var(--pri); animation: pulso 1.5s ease-in-out infinite; }
  @keyframes pulso {
    0%, 100% { opacity: 0.25; transform: scale(0.8); }
    50% { opacity: 1; transform: scale(1); }
  }
  @media (prefers-reduced-motion: reduce) {
    .pulso { animation: none; }
  }
</style>

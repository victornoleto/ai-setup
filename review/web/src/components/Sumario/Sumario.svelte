<script lang="ts">
  // Coluna da esquerda: progresso, as seções (##) com selo e contagem, os subtítulos (###) recuados, e o teclado.
  import Icon from "../Icon.svelte";
  import Progresso from "./Progresso.svelte";
  import LinhaSecao from "./LinhaSecao.svelte";
  import type { Estado } from "../../lib/estado.svelte";

  // tecladoAtivo indefinido: sem o pé do teclado (tela estreita, onde não há teclado).
  let { estado, tecladoAtivo, aoEscolher }: { estado: Estado; tecladoAtivo?: boolean; aoEscolher?: () => void } = $props();

  function ir(id: string) {
    estado.ir(id);
    aoEscolher?.();
  }
  function irSub(secao: string, sub: string) {
    estado.ir(secao);
    aoEscolher?.();
    // depois da rolagem até a seção: o subtítulo fica logo abaixo do cabeçalho preso
    requestAnimationFrame(() => document.getElementById(sub)?.scrollIntoView({ block: "start" }));
  }
</script>

<Progresso p={estado.progresso} secoes={estado.secoes} />
<nav aria-label="Sumário" class="lista">
  <ol>
    {#each estado.secoes as s (s.id)}
      <li>
        <LinhaSecao secao={s} atual={s.id === estado.atualId} anotacoes={estado.anotacoesDe(s.id).length} onclick={() => ir(s.id)} />
        {#if s.subtitulos.length}
          <ul>
            {#each s.subtitulos as sub (sub.id)}
              <li><button class="sub" onclick={() => irSub(s.id, sub.id)}>{sub.titulo}</button></li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
  </ol>
</nav>
{#if tecladoAtivo !== undefined}
  <footer class="pe quiet">
    <span class="estado" class:pausado={!tecladoAtivo}><Icon name="teclado" size={14} />{tecladoAtivo ? "Teclado ativo" : "Teclado pausado"}</span>
    <span class="atalhos"><kbd>J</kbd><kbd>K</kbd> seção · <kbd>A</kbd> aprova · <kbd>R</kbd> resumo</span>
  </footer>
{/if}

<style>
  .lista { flex: 1; min-height: 0; overflow: auto; padding: 6px; }
  ol, ul { list-style: none; margin: 0; padding: 0; }
  ol { display: flex; flex-direction: column; gap: 1px; }
  ul { margin: 0 0 4px 18px; padding-left: 8px; border-left: 1px solid var(--line); }
  .sub {
    width: 100%; padding: 4px 8px; border: 0; border-radius: var(--r-ctl); background: transparent; text-align: left; cursor: pointer;
    font: 400 0.78rem/1.4 var(--sans); color: var(--quiet); transition: background-color 140ms ease, color 140ms ease;
  }
  .sub:hover { background: var(--mist); color: var(--ink); }
  .pe { flex: none; display: flex; flex-direction: column; gap: 6px; padding: 10px 16px 12px; border-top: 1px solid var(--line); font-size: 0.72rem; line-height: 1.4; }
  .estado { display: inline-flex; align-items: center; gap: 6px; color: var(--ink); font-weight: 500; }
  .estado.pausado { color: var(--quiet); font-weight: 400; }
  .atalhos { display: flex; align-items: center; gap: 3px; flex-wrap: wrap; }
  .atalhos kbd { font-size: 0.625rem; padding: 2px 4px; }
</style>

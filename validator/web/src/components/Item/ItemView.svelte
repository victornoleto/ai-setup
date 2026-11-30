<script lang="ts">
  import Icon from "../Icon.svelte";
  import Selo from "../Selo.svelte";
  import ContextoGrupo from "./ContextoGrupo.svelte";
  import CartaoDecidir from "./CartaoDecidir.svelte";
  import Evidencias from "./Evidencias.svelte";
  import Agente from "./Agente.svelte";
  import Anotacoes from "../Resposta/Anotacoes.svelte";
  import { md } from "../../lib/md";
  import { anotavel } from "../../lib/anotador.svelte";
  import { escolhaDe, textoDe, type Acoes } from "../../lib/acoes";
  import type { Estado } from "../../lib/estado.svelte";
  import type { Item } from "../../lib/tipos";

  let { estado, acoes, item, estreito, onabrir }: {
    estado: Estado; acoes: Acoes; item: Item; estreito: boolean; onabrir: (i: number) => void;
  } = $props();
  const grupo = $derived(estado.grupos.find((g) => g.id === item.grupo));
  const n = $derived(estado.indice(item.id) + 1);
</script>

<div class="rolagem">
  <article class="item">
    <ContextoGrupo {grupo} />
    <div class="titulo">
      <div class="meta" data-testid="item-cabecalho">
        <span class="quiet">Item {n} de {estado.itens.length} · {item.tipo === "validar" ? "Validar" : "Decidir"}</span>
        <Selo estado={estado.estadoDe(item.id)} />
      </div>
      <h1>{item.titulo}</h1>
    </div>
    <div class="md contexto" use:anotavel={"contexto"}>{@html md(item.contexto)}</div>
    {#if item.arquivos?.length}
      <ul class="arquivos" aria-label="Arquivos tocados">
        {#each item.arquivos as a (a)}<li>{a}</li>{/each}
      </ul>
    {/if}
    {#if item.link}
      <a class="btn sm vivo" href={item.link} target="_blank" rel="noopener noreferrer"><Icon name="externo" size={14} /><span class="url">Abrir ao vivo · {item.link}</span></a>
    {/if}
    {#if estado.puladoAntes(item.id)}
      <div class="quiet aviso"><Icon name="pular" size={14} />Você pulou este item na rodada anterior.</div>
    {/if}
    {#if item.tipo === "decidir"}
      <CartaoDecidir {item} escolha={escolhaDe(estado, item.id)} onescolher={(i) => acoes.escolher(i)} />
      {#if estreito}
        <div class="coment">
          <label for="comentario-faixa">Comentário ou outra resposta</label>
          <textarea id="comentario-faixa" rows="2" placeholder="Opcional" value={textoDe(estado, item.id)}
            oninput={(e) => (estado.rascunhos[item.id] = e.currentTarget.value)}></textarea>
        </div>
      {/if}
    {/if}
    {#if item.evidencias?.length}
      <Evidencias evidencias={item.evidencias} {onabrir} {estreito} />
    {/if}
    <Agente conferido={item.agente?.conferido} naoVerificado={item.agente?.nao_verificado} />
    {#if estreito && estado.anotacoesDe(item.id).length}
      <Anotacoes {estado} {item} solto />
    {/if}
  </article>
</div>

<style>
  .rolagem { flex: 1; min-height: 0; overflow: auto; padding: 32px 48px; }
  :global(.estreito) .rolagem { padding: 18px 16px; }
  .item { max-width: 784px; margin: 0 auto; display: flex; flex-direction: column; gap: 20px; }
  .titulo { display: flex; flex-direction: column; gap: 8px; }
  .meta { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; font-size: 0.78rem; font-variant-numeric: tabular-nums; }
  h1 { margin: 0; font-size: 1.375rem; font-weight: 700; line-height: 1.3; letter-spacing: -0.025em; overflow-wrap: anywhere; text-wrap: balance; }
  .contexto { line-height: 1.625; overflow-wrap: anywhere; max-width: 72ch; }
  .vivo { align-self: flex-start; max-width: 100%; }
  .arquivos { list-style: none; margin: -8px 0 0; padding: 0; display: flex; flex-wrap: wrap; gap: 6px; }
  .arquivos li { font: 400 0.75rem/1.4 var(--mono); padding: 2px 8px; border-radius: var(--r-ctl); background: var(--mist); overflow-wrap: anywhere; }
  .url { overflow: hidden; text-overflow: ellipsis; }
  .aviso { display: flex; gap: 8px; align-items: center; font-size: 0.86rem; line-height: 1.5; padding: 8px 12px; border: 1px dashed var(--quiet); border-radius: var(--r-base); }
  .coment { display: flex; flex-direction: column; gap: 6px; }
  .coment label { font-weight: 600; font-size: 0.8125rem; }
</style>

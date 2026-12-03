import type { Selo } from "./regras";

// "2026-11-23T21:04:00-03:00" → "21:04" (hora local do navegador).
export function hora(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export const SELO: Record<Selo, { icone: "relogio" | "check" | "lapis" | "mais"; longo: string; curto: string }> = {
  espera: { icone: "relogio", longo: "Espera você", curto: "Espera" },
  aprovada: { icone: "check", longo: "Aprovada", curto: "Aprovada" },
  mudou: { icone: "lapis", longo: "Mudou", curto: "Mudou" },
  nova: { icone: "mais", longo: "Nova", curto: "Nova" },
};

/** "a1b2c3d Corrige o login" → o hash à parte, para sair em mono (uma seção por commit). */
export function partesTitulo(titulo: string): { commit: string | null; texto: string } {
  const m = /^([0-9a-f]{7,40})\s+(.+)$/.exec(titulo);
  return m ? { commit: m[1], texto: m[2] } : { commit: null, texto: titulo };
}

export const plural = (n: number, um: string, varios: string) => `${n} ${n === 1 ? um : varios}`;

// "2026-11-23T21:04:00-03:00" → "21:04" (hora local do navegador).
export function hora(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

export const ESTADO_PALAVRA = {
  espera: "Espera você",
  aprovado: "Aprovado",
  mudanca: "Mudança pedida",
  pulado: "Pulado",
  decidido: "Decidido",
} as const;

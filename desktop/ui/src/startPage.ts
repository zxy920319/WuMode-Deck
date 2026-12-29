export const startKey = "wumode.deck.startPage";
export function initialPage() {
  try {
    const saved = localStorage.getItem(startKey);
    if (saved === "files" || saved === "monitor" || saved === "tasks" || saved === "cleanup") return saved;
  } catch { /* Storage is optional. */ }
  return "home";
}

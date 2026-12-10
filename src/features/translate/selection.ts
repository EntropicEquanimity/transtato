export type SelectionAction = { type: "click" | "shiftClick"; index: number };

export function selectionReducer(state: number[], action: SelectionAction): number[] {
  if (action.type === "click" || state.length === 0) return [action.index];
  const anchor = state[0];
  const from = Math.min(anchor, action.index);
  const to = Math.max(anchor, action.index);
  const out: number[] = [];
  for (let i = from; i <= to; i++) out.push(i);
  return out;
}

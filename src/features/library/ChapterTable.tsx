import { useNavigate } from "react-router-dom";
import type { ChapterRow, ChapterStatus } from "@/lib/ipc";

export const statusLabels: Record<ChapterStatus, string> = {
  raw: "Raw",
  drafted: "Drafted",
  edited: "Edited",
  proofread: "Proofread",
  ready: "Ready",
};

const tone: Record<ChapterStatus, string> = {
  raw: "#8A91A0",
  drafted: "#D9A21F",
  edited: "#3F82E0",
  proofread: "#9461E0",
  ready: "#26A56B",
};

export function StatusChip({ status }: { status: ChapterStatus }) {
  return (
    <span
      className="inline-block px-[10px] py-[4px] rounded-full text-[12px] font-medium"
      style={{
        color: tone[status],
        background: `color-mix(in srgb, ${tone[status]} 16%, transparent)`,
      }}
    >
      {statusLabels[status]}
    </span>
  );
}

export default function ChapterTable({ rows }: { rows: ChapterRow[] }) {
  const navigate = useNavigate();
  if (rows.length === 0) {
    return (
      <p className="p-[16px] border border-[var(--tt-border)] rounded-[14px] text-[var(--tt-muted)]">
        No chapters here yet. Grab one in Browse, or pick a different filter.
      </p>
    );
  }
  const th = "px-[16px] py-[12px] font-medium";
  return (
    <div className="overflow-x-auto border border-[var(--tt-border)] rounded-[14px]">
      <table className="w-full min-w-[520px] border-collapse text-[13px]">
        <thead>
          <tr className="bg-[var(--tt-nav)] text-[var(--tt-muted)] text-left">
            <th scope="col" className={th}>Chapter</th>
            <th scope="col" className={th}>Novel</th>
            <th scope="col" className={th}>Status</th>
            <th scope="col" className={`${th} text-right`}>Updated</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr
              key={r.id}
              onClick={() => navigate(`/translate/${r.id}`)}
              className="border-t border-[var(--tt-border)] cursor-pointer hover:bg-[var(--tt-sel)]"
            >
              <td className="px-[16px] py-[12px]">
                <button type="button" className="font-medium text-left cursor-pointer">
                  {r.number} · {r.titleEn || r.titleSrc}
                </button>
              </td>
              <td className="px-[16px] py-[12px]">{r.novelTitle}</td>
              <td className="px-[16px] py-[12px]">
                <StatusChip status={r.status} />
              </td>
              <td className="px-[16px] py-[12px] text-right text-[var(--tt-muted)]">
                {r.updatedAt.slice(0, 10)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

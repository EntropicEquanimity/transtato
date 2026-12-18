import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Chapter, Paragraph } from "@/lib/ipc";
import ChapterView from "./ChapterView";

vi.mock("@/lib/ipc", () => ({ updateChapterMeta: vi.fn(), getSetting: vi.fn().mockResolvedValue(true), setSetting: vi.fn().mockResolvedValue(undefined) }));
vi.mock("@/features/narration/useNarration", async (orig) => ({
  ...(await orig<typeof import("@/features/narration/useNarration")>()),
  useNarration: () => ({ play: vi.fn(), stop: vi.fn(), speakingId: null, missingVoice: true, error: null }),
}));
vi.mock("@/features/narration/useDraftNarration", () => ({
  useDraftNarration: () => ({ play: vi.fn(), stop: vi.fn(), speakingId: null, missingVoice: false }),
}));

const chap: Chapter = { id: 1, novelId: 1, number: 1, titleSrc: "第一章", titleEn: "", url: null, status: "raw", rawVersion: 1, updatedAt: "", part: null, kind: "chapter" };
const para: Paragraph = { id: 1, chapterId: 1, rawVersion: 1, idx: 0, text: "你好", draft: null, staleDraft: false };

it("Got it closes the Read aloud note even when Windows has no voice for the language", async () => {
  render(<ChapterView chapter={chap} onChapterChange={() => {}} paragraphs={[para]} selected={[]} showDrafts showRaws sourceLang="zh" onSelect={() => {}} />);
  expect(screen.getByRole("dialog", { name: "Read aloud" })).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "Got it" }));
  expect(screen.queryByRole("dialog", { name: "Read aloud" })).toBeNull();
});

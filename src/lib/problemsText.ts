import type { Problem } from "./types";

/** Plain-text copy of a file's problems, for pasting into a chat or an issue. */
export function problemsAsText(fileName: string, problems: Problem[]): string {
  const lines = problems.map((p) => {
    const where = p.line === 0 ? "" : `line ${p.line} (${p.path}): `;
    const hint = p.hint === null ? "" : ` ${p.hint}`;
    return `- ${where}${p.message}.${hint}`;
  });
  return [fileName, ...lines].join("\n");
}

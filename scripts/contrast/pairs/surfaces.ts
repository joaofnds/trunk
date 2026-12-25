export const PAGE = "--color-bg";
export const SURFACE = "--color-surface";
export const RAISED = "--color-surface-raised";
export const GROUP = "--color-surface-group";
export const CARD = "--color-comment-card-bg";
export const CARD_HEADER = "--color-comment-card-header-bg";

/** What a source line paints over the pane, by the kind of line. */
export const LINE_TINTS = {
	context: [],
	add: ["--color-diff-add-bg"],
	delete: ["--color-diff-delete-bg"],
	"selected add": ["--color-diff-add-bg", "--color-selected-lines"],
	"selected delete": ["--color-diff-delete-bg", "--color-selected-lines"],
} as const;

export function tint(color: string, percent: number): string {
	return `color-mix(in oklch, ${color} ${percent}%, transparent)`;
}

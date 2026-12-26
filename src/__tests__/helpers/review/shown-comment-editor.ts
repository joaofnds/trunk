import { fireEvent, render, screen } from "@testing-library/svelte";
import type { EscapeKey } from "../../../components/review/CommentEditor.svelte";
import CommentEditor from "../../../components/review/CommentEditor.svelte";
import type { Delivery } from "../../../lib/command-arguments.js";
import type { BatchChoice } from "../../../lib/review/batch.js";
import type { CommentDraft } from "../../../lib/review/review-composer.svelte.js";
import { WrittenComment } from "./written-comment.svelte.js";

export function showCommentEditor({
	text = "",
	busy = null,
	savable = true,
	...overrides
}: Partial<
	CommentDraft & {
		batch: BatchChoice;
		escapeKey: EscapeKey;
		collapsible: boolean;
	}
> = {}) {
	const calls: string[] = [];
	const draft = new WrittenComment({ text, busy, savable });
	const props = {
		draft,
		label: "Comment",
		placeholder: "Leave a comment",
		submitLabel: "Comment",
		batch: "offer" as const,
		escapeKey: "leaves" as const,
		onsubmit: (delivery: Delivery) => calls.push(delivery),
		oncancel: () => calls.push("cancel"),
		...overrides,
	};
	render(CommentEditor, { props });
	const field = screen.getByRole("textbox", {
		name: "Comment",
	}) as HTMLTextAreaElement;
	return { calls, draft, field };
}

export function frameOf(field: HTMLElement): Element {
	const frame = field.closest('[data-testid="comment-editor"]');
	if (!frame) throw new Error("the field sits in no frame");

	return frame;
}

export async function typeMarked(field: HTMLTextAreaElement, marked: string) {
	const start = marked.indexOf("[");
	const value = marked.replace("[", "").replace("]", "");
	await fireEvent.input(field, { target: { value } });
	if (start >= 0) field.setSelectionRange(start, marked.indexOf("]") - 1);
	else field.setSelectionRange(value.length, value.length);
}

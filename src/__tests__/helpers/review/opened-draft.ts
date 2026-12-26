import { DraftText } from "../../../lib/review/draft-text.svelte.js";

export function openDraft(text: string): DraftText {
	const draft = new DraftText();
	draft.open(text);
	return draft;
}

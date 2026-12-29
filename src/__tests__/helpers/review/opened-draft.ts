import { DraftText } from "../../../lib/review/draft-text.svelte.js";
import { shownAtOnce } from "./shown-at-once.js";

export function openDraft(
	text: string,
	showSaved: () => Promise<void> = shownAtOnce,
): DraftText {
	const draft = new DraftText(showSaved);
	draft.open(text);

	return draft;
}

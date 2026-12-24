import { onMount } from "svelte";
import type { Thread, ThreadState } from "../command-replies.js";
import { focusInEditable, keyChord } from "../keyboard.js";
import type { ReviewCursor } from "./review-cursor.svelte.js";
import { REVIEW_KEYS } from "./review-shortcuts.js";

interface ReviewKeysView {
	readonly cursor: ReviewCursor;
	/** Whether the panel is on screen and takes keys. */
	active(): boolean;
	/** The panel and the list of reviews beside it. The keys work from either,
	 *  and a control anywhere else keeps its own. */
	owns(element: Element): boolean;
	/** Goes to the code of a thread, if it has any. */
	open(thread: Thread): void;
	reply(thread: Thread): void;
	setState(thread: Thread, state: ThreadState): void;
}

/** What the keys do, as the panel says it under the threads. */
export const REVIEW_KEY_LEGEND: readonly {
	readonly keys: readonly string[];
	readonly meaning: string;
}[] = [
	{ keys: ["J", "K"], meaning: "move" },
	{ keys: ["↵"], meaning: "open code" },
	{ keys: [REVIEW_KEYS.reply.toUpperCase()], meaning: "reply" },
	{ keys: [REVIEW_KEYS.done.toUpperCase()], meaning: "done" },
	{ keys: [REVIEW_KEYS.dismissed.toUpperCase()], meaning: "dismiss" },
	{ keys: [REVIEW_KEYS.open.toUpperCase()], meaning: "reopen" },
];

const STATES: Partial<Record<string, ThreadState>> = {
	[REVIEW_KEYS.done]: "done",
	[REVIEW_KEYS.dismissed]: "dismissed",
	[REVIEW_KEYS.open]: "open",
};

/** Runs the review's own keys until the component being initialised is
 *  gone. */
export function onReviewKeys(view: ReviewKeysView): void {
	function listens({ target }: KeyboardEvent): boolean {
		// A key typed into a field is the field's, wherever the focus went since.
		const typed = target instanceof Element && focusInEditable(target);
		if (typed || !view.active()) return false;

		const focused = document.activeElement;
		if (focused === null || focused === document.body) return true;
		return view.owns(focused) && !focusInEditable(focused);
	}

	function press(event: KeyboardEvent) {
		if (!listens(event)) return;

		const chord = keyChord(event);
		if (chord === "j") view.cursor.step(1);
		else if (chord === "k") view.cursor.step(-1);
		else if (view.cursor.thread) act(chord, view.cursor.thread, event);
	}

	function act(chord: string, thread: Thread, event: KeyboardEvent) {
		const state = STATES[chord];
		if (state !== undefined) {
			if (!event.repeat && thread.allowed_transitions.includes(state)) {
				view.setState(thread, state);
			}
		} else if (chord === "Enter") {
			if (!pressesAControl(document.activeElement)) view.open(thread);
		} else if (chord === REVIEW_KEYS.reply) {
			event.preventDefault();
			view.reply(thread);
		}
	}

	onMount(() => {
		window.addEventListener("keydown", press);
		return () => window.removeEventListener("keydown", press);
	});
}

function pressesAControl(element: Element | null): boolean {
	return (
		element instanceof HTMLButtonElement || element instanceof HTMLAnchorElement
	);
}

import { onMount } from "svelte";
import type { RebaseAction } from "../command-arguments.js";
import { inputMethodTakes, keyChord } from "../keyboard.js";
import type { RebaseMessage } from "./rebase-message.svelte.js";
import type { RebasePlan } from "./rebase-plan.svelte.js";

interface RebaseKeysView {
	readonly plan: RebasePlan;
	readonly message: RebaseMessage;
	/** The editor on the page. Each open tab has its own in the one document,
	 *  and answers only the keys pressed in it. */
	editor(): HTMLElement | undefined;
	messageDialog(): HTMLElement | null;
	held(): boolean;
	act(action: RebaseAction): void;
	move(direction: 1 | -1): void;
	reveal(): void;
}

const ACTIONS: Partial<Record<string, RebaseAction>> = {
	p: "pick",
	s: "squash",
	r: "reword",
	d: "drop",
};

/** Runs the rebase editor's own keys until the component being initialised is
 *  gone. */
export function onRebaseKeys(view: RebaseKeysView): void {
	function press(event: KeyboardEvent) {
		const target = event.target;
		if (!(target instanceof Element) || !view.editor()?.contains(target)) {
			return;
		}

		if (view.held() || event.defaultPrevented || inputMethodTakes(event)) {
			return;
		}

		if (view.messageDialog()?.contains(target)) {
			event.stopPropagation();
			if (event.key === "Escape") view.message.close();
			return;
		}

		if (target.closest("input, textarea, search")) return;

		const command = commandOf(keyChord(event), view);
		if (!command) return;

		event.preventDefault();
		command();
	}

	onMount(() => {
		document.addEventListener("keydown", press);
		return () => document.removeEventListener("keydown", press);
	});
}

function commandOf(
	chord: string,
	view: RebaseKeysView,
): (() => void) | undefined {
	// Shift is held by the letter a user types in capitals.
	const action = ACTIONS[chord.replace(/^Shift\+(?=.$)/, "")];
	if (action) return () => act(action, view);

	if (chord === "ArrowUp") return () => step(-1, view);

	if (chord === "ArrowDown") return () => step(1, view);

	if (chord === "Shift+ArrowUp") return () => view.move(-1);

	if (chord === "Shift+ArrowDown") return () => view.move(1);

	if (chord === "Escape" && view.message.open) {
		return () => view.message.close();
	}

	return undefined;
}

function act(action: RebaseAction, view: RebaseKeysView): void {
	view.act(action);
	if (action === "reword") {
		view.message.edit(view.plan.cursor);
		return;
	}

	step(1, view);
}

function step(direction: 1 | -1, view: RebaseKeysView): void {
	view.plan.step(direction);
	view.reveal();
}

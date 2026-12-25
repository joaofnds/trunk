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
	/** The dialog the message is written in, which keeps its own keys. */
	messageDialog(): HTMLElement | null;
	/** Whether git is running the plan, which holds it as it is. */
	held(): boolean;
	/** Gives the commit at the cursor another action. */
	act(action: RebaseAction): void;
	/** Moves the commit at the cursor. */
	move(direction: 1 | -1): void;
	/** Brings the commit at the cursor into view. */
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
	const { plan, message } = view;

	function act(action: RebaseAction) {
		view.act(action);
		if (action === "reword") {
			message.edit(plan.cursor);
			return;
		}

		plan.step(1);
		view.reveal();
	}

	/** What a chord does to the plan, or undefined for one it does not take. */
	function commandOf(chord: string): (() => void) | undefined {
		// Shift is held by the letter a user types in capitals.
		const action = ACTIONS[chord.replace(/^Shift\+(?=.$)/, "")];
		if (action) return () => act(action);

		if (chord === "ArrowUp" || chord === "ArrowDown") {
			return () => {
				plan.step(chord === "ArrowUp" ? -1 : 1);
				view.reveal();
			};
		}
		if (chord === "Shift+ArrowUp") return () => view.move(-1);
		if (chord === "Shift+ArrowDown") return () => view.move(1);
		if (chord === "Escape" && message.open) return () => message.close();

		return undefined;
	}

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
			if (event.key === "Escape") message.close();
			return;
		}
		if (target.closest("input, textarea, search")) return;

		const command = commandOf(keyChord(event));
		if (!command) return;

		event.preventDefault();
		command();
	}

	onMount(() => {
		document.addEventListener("keydown", press);
		return () => document.removeEventListener("keydown", press);
	});
}

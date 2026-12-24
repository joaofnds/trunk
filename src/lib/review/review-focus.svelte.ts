import { tick } from "svelte";
import { focusInEditable } from "../keyboard.js";
import type { ReviewCursor } from "./review-cursor.svelte.js";

interface ReviewFocusView {
	readonly cursor: ReviewCursor;
	panel(): HTMLElement | undefined;
	/** Whether the panel is on screen and takes keys. */
	visible(): boolean;
	/** Whether the panel shows in its own tab, in front or not. */
	shown(): boolean;
	tabActive(): boolean;
}

const SELECTED_TAB = '[data-tab-id] > [role="tab"][aria-selected="true"]';

/** Brings the keyboard back to where it was in the review when the panel comes
 *  on screen: to the editor the reader typed in, or to the thread the keys act
 *  on. Construct during component initialisation. */
export class ReviewFocus {
	#editor: HTMLElement | null = null;
	#wasShown = false;
	#wasVisible = false;
	#leftForCode = false;

	constructor(private readonly view: ReviewFocusView) {
		$effect(() => {
			const visible = view.visible();
			const appearing = visible && !this.#wasVisible;
			// A tab that comes back finds its panel as the reader left it, who may
			// have scrolled away from the thread the keys act on.
			const resuming = this.#wasShown;
			this.#wasShown = view.shown();
			this.#wasVisible = visible;
			if (!appearing) return;

			const reveals = this.#leftForCode && !resuming;
			if (reveals) this.#leftForCode = false;

			const left = document.activeElement;
			let current = true;
			void tick().then(() => {
				if (current && view.visible()) this.#take(left, reveals);
			});

			return () => {
				current = false;
			};
		});
	}

	/** Hears that the reader goes to the code of the thread the keys act on,
	 *  which is brought into view when they come back. */
	readonly leaveForCode = (): void => {
		this.#leftForCode = true;
	};

	/** Hears where in the panel the focus goes. */
	readonly remember = ({ target }: FocusEvent): void => {
		const editing = target instanceof HTMLElement && focusInEditable(target);
		this.#editor = editing ? target : null;
	};

	/** Hears that the focus leaves something in the panel. */
	readonly forget = (): void => {
		// A tab going inert blurs its editor before the next tab takes the focus.
		if (this.view.tabActive()) this.#editor = null;
	};

	/** Takes the focus, unless something else has claimed it since `left` held
	 *  it. */
	#take(left: Element | null, reveals: boolean): void {
		const editor = this.#editor;
		const focused = document.activeElement;
		if (focused !== editor) this.#editor = null;

		if (focused !== null && focused !== document.body) {
			const leftOnTab = focused === left && focused.matches(SELECTED_TAB);
			if (!leftOnTab) return;
		} else if (editor?.isConnected && !editor.closest("[hidden], [inert]")) {
			editor.focus({ preventScroll: true });
			if (document.activeElement === editor) return;
		}

		this.#editor = null;
		const card = this.view.cursor.card;
		(card ?? this.view.panel())?.focus({ preventScroll: true });
		if (reveals) card?.scrollIntoView({ block: "nearest" });
	}
}

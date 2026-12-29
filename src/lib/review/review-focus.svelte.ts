import { tick } from "svelte";
import { focusInEditable } from "../keyboard.js";
import type { ReviewCursor } from "./review-cursor.svelte.js";

interface ReviewFocusView {
	readonly cursor: ReviewCursor;
	panel(): HTMLElement | undefined;
	visible(): boolean;
	/** True while the panel shows in its own tab, in front or not. */
	shown(): boolean;
	tabActive(): boolean;
}

const SELECTED_TAB = '[data-tab-id] > [role="tab"][aria-selected="true"]';

/** The keyboard goes back to the editor the reader typed in, or to the thread
 *  the keys act on. */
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

			const focusedBefore = document.activeElement;
			let current = true;
			void tick().then(() => {
				if (!current || !view.visible()) return;

				const card = this.#restoreFocus(focusedBefore);
				if (reveals) card?.scrollIntoView({ block: "nearest" });
			});

			return () => {
				current = false;
			};
		});
	}

	readonly leaveForCode = (): void => {
		this.#leftForCode = true;
	};

	readonly remember = ({ target }: FocusEvent): void => {
		const editing = target instanceof HTMLElement && focusInEditable(target);
		this.#editor = editing ? target : null;
	};

	readonly forget = (): void => {
		// A tab going inert blurs its editor before the next tab takes the focus.
		if (this.view.tabActive()) this.#editor = null;
	};

	/** Answers the card where the focus landed there. */
	#restoreFocus(focusedBefore: Element | null): HTMLElement | null {
		const editor = this.#editor;
		const focused = document.activeElement;
		if (focused !== editor) this.#editor = null;

		if (focused !== null && focused !== document.body) {
			const staysOnTab =
				focused === focusedBefore && focused.matches(SELECTED_TAB);
			if (!staysOnTab) return null;
		} else if (editor?.isConnected && !editor.closest("[hidden], [inert]")) {
			editor.focus({ preventScroll: true });
			if (document.activeElement === editor) return null;
		}

		this.#editor = null;
		const card = this.view.cursor.card;
		(card ?? this.view.panel())?.focus({ preventScroll: true });

		return card;
	}
}

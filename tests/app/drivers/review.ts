import {
	THREAD_PRESETS,
	type ThreadPreset,
} from "../../../src/lib/review/review-filter.js";
import { waitFor } from "../harness/wait.js";
import {
	enabledButton,
	enabledControl,
	enabledIn,
	firstMatching,
	textOf,
	toneOf,
	visibleElement,
} from "./dom.js";

const SHOW_THREADS = '[aria-label="Show review threads"]';
const REVIEW = '[aria-label="Review"]';
const VIEW_BADGE = '[aria-label$="review comments in this view"]';
const COPY = /^Copy \d+ (?:shown )?threads?$/;
const SEND = /^Send (?:all )?\d+$/;
const SEND_POPOVER = "dialog[aria-labelledby]";
const SHOW_ALL = "Show all";
const PANEL = 'section[aria-label="Review threads"]';
const PANEL_HEADER = `${PANEL} > header`;
const PRESETS = `${PANEL_HEADER} fieldset button[aria-pressed]`;
const UNREAD_DOT = ".unread-dot";
const ACTIVE_REVIEW_RADIO =
	'nav[aria-label="Reviews"] button[aria-label^="Active review "][aria-pressed="true"]';
const NEW_REVIEW = 'nav[aria-label="Reviews"] [aria-label="New review"]';

function presetLabel(preset: ThreadPreset): string {
	const found = THREAD_PRESETS.find((candidate) => candidate.id === preset);
	if (!found) throw new Error(`no preset ${preset}`);
	return found.label;
}

function presetButton(preset: ThreadPreset): HTMLElement | null {
	const label = presetLabel(preset);
	return firstMatching(PRESETS, (text) => text.startsWith(label));
}

/** The review panel, and the review controls and counts in the toolbar. */
export class ReviewDriver {
	/** Hides every review thread from the toolbar's threads toggle and waits
	 *  for its visible effect. */
	async hideThreads(observePresentation: () => boolean): Promise<void> {
		const toggle = await waitFor("the review threads toggle", () =>
			enabledControl('[aria-label="Hide review threads"]'),
		);
		toggle.click();

		await waitFor("the review threads to hide", () =>
			document.querySelector(SHOW_THREADS) && observePresentation()
				? true
				: null,
		);
	}

	/** Shows the review threads again from the toolbar's threads toggle, which
	 *  restores the threads the panel showed before, and waits for its visible
	 *  effect. */
	async showThreads(observePresentation: () => boolean): Promise<void> {
		const toggle = await waitFor("the review threads toggle", () =>
			enabledControl(SHOW_THREADS),
		);
		toggle.click();

		await waitFor("the review threads to show", () =>
			!document.querySelector(SHOW_THREADS) && observePresentation()
				? true
				: null,
		);
	}

	/** Presses one of the review panel's presets, which needs the panel open
	 *  on a review with threads, and waits for its visible effect. */
	async pickPreset(
		preset: ThreadPreset,
		observePresentation: () => boolean,
	): Promise<void> {
		const label = presetLabel(preset);
		const button = await waitFor(`the ${label} preset`, () =>
			presetButton(preset),
		);
		button.click();

		await waitFor(`the ${label} preset to show`, () =>
			this.preset() === preset && observePresentation() ? true : null,
		);
	}

	/** Presses the panel's Show all, which shows every thread again, and waits
	 *  for its All preset to be pressed. */
	async showAll(): Promise<void> {
		const button = await waitFor("the panel's Show all", () =>
			enabledButton(SHOW_ALL),
		);
		button.click();

		await waitFor("the All preset to show", () =>
			this.preset() === "all" ? true : null,
		);
	}

	/** "none" while the toolbar hides every thread, otherwise the preset the
	 *  panel shows, or null when it shows a mix no preset holds or is not
	 *  mounted. */
	preset(): ThreadPreset | "none" | null {
		if (document.querySelector(SHOW_THREADS)) return "none";
		const pressed = THREAD_PRESETS.find(
			(candidate) =>
				presetButton(candidate.id)?.getAttribute("aria-pressed") === "true",
		);
		return pressed?.id ?? null;
	}

	/** What the review panel says about a read of its review still running or
	 *  failed, or null when it says neither. */
	readNotice(): string | null {
		const notice = document.querySelector<HTMLElement>(
			`${PANEL} [role="status"], ${PANEL} [role="alert"]`,
		);
		return notice?.textContent?.trim() ?? null;
	}

	/** The id of the review the panel marks active, or null when none is. */
	activeReviewId(): string | null {
		const radio = document.querySelector<HTMLElement>(ACTIVE_REVIEW_RADIO);
		const label = radio?.getAttribute("aria-label");
		return label ? label.slice("Active review ".length) : null;
	}

	/** The header's Send N, which reads null while the review holds nothing. */
	sendLabel(): string | null {
		return (
			firstMatching("button", (text) => SEND.test(text))?.textContent?.trim() ??
			null
		);
	}

	/** Sends the held batch: the header's Send N opens a popover that says
	 *  what sending does, and its own Send is the press that sends. Resolves
	 *  once the header stops offering Send N, which it does only once nothing
	 *  is held. */
	async send(): Promise<void> {
		const button = await waitFor("an enabled send button", () => {
			const found = firstMatching("button", (text) => SEND.test(text));
			return found instanceof HTMLButtonElement && !found.disabled
				? found
				: null;
		});

		button.click();

		const confirm = await waitFor("the send popover", () =>
			enabledIn(document.querySelector<HTMLElement>(SEND_POPOVER), "Send"),
		);

		confirm.click();

		await waitFor("the batch to send", () =>
			this.sendLabel() === null ? true : null,
		);
	}

	/** Presses the toolbar's Review button, swapping the center pane to the
	 *  review panel. */
	async openPanel(): Promise<void> {
		const button = await waitFor("the review button", () =>
			enabledControl(REVIEW),
		);

		button.click();
		await waitFor("the review panel to open", () =>
			button.getAttribute("aria-pressed") === "true" ? true : null,
		);
	}

	/** Whether the review panel is what the center pane shows. */
	panelShown(): boolean {
		return visibleElement(PANEL) !== null;
	}

	/** Starts a new review from the panel's review column, which makes it the
	 *  active one, and returns its id. */
	async newReview(): Promise<string> {
		const before = this.activeReviewId();
		const button = await waitFor("the new review button", () =>
			enabledControl(NEW_REVIEW),
		);
		button.click();
		return waitFor("the new review to become active", () => {
			const active = this.activeReviewId();
			return active !== null && active !== before ? active : null;
		});
	}

	/** Picks a review in the panel's review column, so the panel shows it. */
	async showReview(id: string): Promise<void> {
		const button = await waitFor(`review ${id} in the review column`, () =>
			enabledControl(
				`nav[aria-label="Reviews"] [aria-label="Show review ${id}"]`,
			),
		);

		button.click();
	}

	/** Closes the review panel and returns to the repository layout. */
	async closePanel(): Promise<void> {
		const button = await waitFor("the review button", () =>
			enabledControl(REVIEW),
		);
		button.click();
		await waitFor("the review panel to close", () =>
			this.panelShown() ? null : true,
		);
	}

	/** What the panel's header says about unread threads, or null when it says
	 *  nothing. */
	unreadSummary(): string | null {
		const dot = document.querySelector(`${PANEL_HEADER} ${UNREAD_DOT}`);

		return dot?.parentElement ? textOf(dot.parentElement) : null;
	}

	/** Reads the badge on the Review button, or null when the count is hidden. */
	reviewBadgeCount(): number | null {
		const badge = document.querySelector<HTMLElement>(
			`${REVIEW} .toolbar-badge`,
		);
		if (!badge) return null;

		const value = textOf(badge);
		if (!value) return null;

		const count = Number(value);
		return Number.isFinite(count) ? count : null;
	}

	/** The semantic tone on the Review toolbar count pill. */
	reviewBadgeTone(): string | null {
		const badge = document.querySelector<HTMLElement>(
			`${REVIEW} .toolbar-badge`,
		);
		return badge ? toneOf(badge) : null;
	}

	/** The count on the toolbar pill for comments in the current diff. */
	viewBadgeCount(): number | null {
		const badge = document.querySelector<HTMLElement>(VIEW_BADGE);
		const count = Number(badge?.textContent?.trim());
		return badge && Number.isFinite(count) ? count : null;
	}

	/** The semantic tone on the current-diff toolbar pill. */
	viewBadgeTone(): string | null {
		const badge = document.querySelector<HTMLElement>(VIEW_BADGE);
		return badge ? toneOf(badge) : null;
	}

	/** The header's Copy: off while the panel shows no thread, and absent when
	 *  no review header is on screen. */
	copyState(): "absent" | "disabled" | "enabled" {
		const button = firstMatching("button", (text) => COPY.test(text));
		if (!(button instanceof HTMLButtonElement)) return "absent";

		return button.disabled ? "disabled" : "enabled";
	}

	/** Copies the review doc, which is what renders it. */
	async copyDoc(): Promise<void> {
		const button = await waitFor("an enabled copy button", () =>
			firstMatching("button:enabled", (text) => COPY.test(text)),
		);

		button.click();
	}
}

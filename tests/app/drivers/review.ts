import { textOf } from "../../../src/__tests__/helpers/shown-text.js";
import { isEnabled } from "../../../src/drive-gestures.js";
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
const COUNT_BADGE = '[role="img"]';
const UNREAD_MARK = '[data-testid="unread-mark"]';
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

export class ReviewDriver {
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

	readNotice(): string | null {
		const notice = document.querySelector<HTMLElement>(
			`${PANEL} [role="status"], ${PANEL} [role="alert"]`,
		);
		return notice?.textContent?.trim() ?? null;
	}

	activeReviewId(): string | null {
		const radio = document.querySelector<HTMLElement>(ACTIVE_REVIEW_RADIO);
		const label = radio?.getAttribute("aria-label");
		return label ? label.slice("Active review ".length) : null;
	}

	sendLabel(): string | null {
		return (
			firstMatching("button", (text) => SEND.test(text))?.textContent?.trim() ??
			null
		);
	}

	async send(): Promise<void> {
		const button = await waitFor("an enabled send button", () => {
			const found = firstMatching("button", (text) => SEND.test(text));
			return found instanceof HTMLButtonElement && isEnabled(found)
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

	async openPanel(): Promise<void> {
		const button = await waitFor("the review button", () =>
			enabledControl(REVIEW),
		);

		button.click();
		await waitFor("the review panel to open", () =>
			button.getAttribute("aria-pressed") === "true" ? true : null,
		);
	}

	panelShown(): boolean {
		return visibleElement(PANEL) !== null;
	}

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

	async showReview(id: string): Promise<void> {
		const button = await waitFor(`review ${id} in the review column`, () =>
			enabledControl(
				`nav[aria-label="Reviews"] [aria-label="Show review ${id}"]`,
			),
		);

		button.click();
	}

	async closePanel(): Promise<void> {
		const button = await waitFor("the review button", () =>
			enabledControl(REVIEW),
		);
		button.click();
		await waitFor("the review panel to close", () =>
			this.panelShown() ? null : true,
		);
	}

	unreadSummary(): string | null {
		const mark = document.querySelector<HTMLElement>(
			`${PANEL_HEADER} ${UNREAD_MARK}`,
		);

		return mark ? textOf(mark) : null;
	}

	reviewBadgeCount(): number | null {
		const badge = document.querySelector<HTMLElement>(
			`${REVIEW} ${COUNT_BADGE}`,
		);
		if (!badge) return null;

		const value = textOf(badge);
		if (!value) return null;

		const count = Number(value);
		return Number.isFinite(count) ? count : null;
	}

	reviewBadgeTone(): string | null {
		const badge = document.querySelector<HTMLElement>(
			`${REVIEW} ${COUNT_BADGE}`,
		);
		return badge ? toneOf(badge) : null;
	}

	viewBadgeCount(): number | null {
		const badge = document.querySelector<HTMLElement>(VIEW_BADGE);
		const count = Number(badge?.textContent?.trim());
		return badge && Number.isFinite(count) ? count : null;
	}

	viewBadgeTone(): string | null {
		const badge = document.querySelector<HTMLElement>(VIEW_BADGE);
		return badge ? toneOf(badge) : null;
	}

	copyState(): "absent" | "disabled" | "enabled" {
		const button = copyButton();
		if (button === null) return "absent";

		return isHeld(button) ? "disabled" : "enabled";
	}

	async copyDoc(): Promise<void> {
		const button = await waitFor("an enabled copy button", () => {
			const shown = copyButton();
			return shown !== null && !isHeld(shown) ? shown : null;
		});

		button.click();
	}
}

function copyButton(): HTMLButtonElement | null {
	const label = firstMatching("button > span", (text) => COPY.test(text));
	return label?.closest("button") ?? null;
}

const isHeld = (button: HTMLButtonElement): boolean =>
	button.getAttribute("aria-disabled") === "true";

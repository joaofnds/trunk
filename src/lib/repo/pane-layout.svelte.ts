import { onMount } from "svelte";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import type { Preference } from "../settings/preferences.js";
import {
	DEFAULT_LEFT_PANE_WIDTH,
	DEFAULT_RIGHT_PANE_WIDTH,
	leftPaneCollapsedPreference,
	leftPaneWidthPreference,
	reviewLeftPaneCollapsedPreference,
	rightPaneCollapsedPreference,
	rightPaneWidthPreference,
} from "./pane-preferences.js";
import {
	reportPaneLayoutUnread,
	reportPaneLayoutUnsaved,
} from "./side-panes.svelte.js";

interface PaneLayoutView {
	/** Whether the window shows a review, which has a left pane of its own and
	 *  no right one. */
	reviewing(): boolean;
}

/** The side panes every tab of the window shares: how wide each is and whether
 *  it is folded away. Construct during component initialisation. */
export class PaneLayout {
	readonly #leftWidth = new LoadedPreference(DEFAULT_LEFT_PANE_WIDTH);
	readonly #rightWidth = new LoadedPreference(DEFAULT_RIGHT_PANE_WIDTH);
	readonly #leftCollapsed = new LoadedPreference(false);
	readonly #reviewLeftCollapsed = new LoadedPreference(false);
	readonly #rightCollapsed = new LoadedPreference(false);

	constructor(private readonly view: PaneLayoutView) {
		onMount(() => {
			this.#leftWidth.load(
				leftPaneWidthPreference.read,
				reportPaneLayoutUnread,
			);
			this.#rightWidth.load(
				rightPaneWidthPreference.read,
				reportPaneLayoutUnread,
			);
			this.#leftCollapsed.load(
				leftPaneCollapsedPreference.read,
				reportPaneLayoutUnread,
			);
			this.#rightCollapsed.load(
				rightPaneCollapsedPreference.read,
				reportPaneLayoutUnread,
			);
			this.#reviewLeftCollapsed.load(
				reviewLeftPaneCollapsedPreference.read,
				reportPaneLayoutUnread,
			);
		});
	}

	get leftWidth(): number {
		return this.#leftWidth.value;
	}

	get rightWidth(): number {
		return this.#rightWidth.value;
	}

	get leftCollapsed(): boolean {
		return this.#leftCollapsed.value;
	}

	get reviewLeftCollapsed(): boolean {
		return this.#reviewLeftCollapsed.value;
	}

	get rightCollapsed(): boolean {
		return this.#rightCollapsed.value;
	}

	resizeLeft(width: number): void {
		this.#leftWidth.choose(width);
	}

	resizeRight(width: number): void {
		this.#rightWidth.choose(width);
	}

	/** Folds or opens the left pane of whichever view the window shows. */
	collapseLeft(collapsed: boolean): void {
		if (this.view.reviewing()) {
			keep(
				this.#reviewLeftCollapsed,
				reviewLeftPaneCollapsedPreference,
				collapsed,
			);
		} else {
			keep(this.#leftCollapsed, leftPaneCollapsedPreference, collapsed);
		}
	}

	/** Folds or opens the detail pane. A review shows none, so nothing in one
	 *  may close the graph's. */
	collapseRight(collapsed: boolean): void {
		if (this.view.reviewing()) return;

		keep(this.#rightCollapsed, rightPaneCollapsedPreference, collapsed);
	}

	toggleLeft(): void {
		this.collapseLeft(
			!(this.view.reviewing() ? this.reviewLeftCollapsed : this.leftCollapsed),
		);
	}

	toggleRight(): void {
		this.collapseRight(!this.rightCollapsed);
	}
}

function keep(
	shown: LoadedPreference<boolean>,
	saved: Preference<boolean>,
	collapsed: boolean,
): void {
	shown.choose(collapsed);
	void saved.save(collapsed).catch(reportPaneLayoutUnsaved);
}

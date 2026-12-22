import { onMount } from "svelte";
import {
	type LoadedPreference,
	loadedPreference,
} from "./loaded-preference.svelte.js";
import {
	reportPaneLayoutUnread,
	reportPaneLayoutUnsaved,
} from "./side-panes.svelte.js";
import {
	DEFAULT_LEFT_PANE_WIDTH,
	DEFAULT_RIGHT_PANE_WIDTH,
	getLeftPaneCollapsed,
	getLeftPaneWidth,
	getReviewLeftPaneCollapsed,
	getRightPaneCollapsed,
	getRightPaneWidth,
	setLeftPaneCollapsed,
	setReviewLeftPaneCollapsed,
	setRightPaneCollapsed,
} from "./store.js";

interface PaneLayoutView {
	/** Whether the window shows a review, which has a left pane of its own and
	 *  no right one. */
	reviewing(): boolean;
}

/** The side panes every tab of the window shares: how wide each is and whether
 *  it is folded away. Construct during component initialisation. */
export class PaneLayout {
	readonly #leftWidth = loadedPreference(DEFAULT_LEFT_PANE_WIDTH);
	readonly #rightWidth = loadedPreference(DEFAULT_RIGHT_PANE_WIDTH);
	readonly #leftCollapsed = loadedPreference(false);
	readonly #reviewLeftCollapsed = loadedPreference(false);
	readonly #rightCollapsed = loadedPreference(false);

	constructor(private readonly view: PaneLayoutView) {
		onMount(() => {
			this.#leftWidth.load(getLeftPaneWidth, reportPaneLayoutUnread);
			this.#rightWidth.load(getRightPaneWidth, reportPaneLayoutUnread);
			this.#leftCollapsed.load(getLeftPaneCollapsed, reportPaneLayoutUnread);
			this.#rightCollapsed.load(getRightPaneCollapsed, reportPaneLayoutUnread);
			this.#reviewLeftCollapsed.load(
				getReviewLeftPaneCollapsed,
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
		if (this.view.reviewing())
			keep(this.#reviewLeftCollapsed, setReviewLeftPaneCollapsed, collapsed);
		else keep(this.#leftCollapsed, setLeftPaneCollapsed, collapsed);
	}

	/** Folds or opens the detail pane. A review shows none, so nothing in one
	 *  may close the graph's. */
	collapseRight(collapsed: boolean): void {
		if (this.view.reviewing()) return;

		keep(this.#rightCollapsed, setRightPaneCollapsed, collapsed);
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
	preference: LoadedPreference<boolean>,
	save: (collapsed: boolean) => Promise<void>,
	collapsed: boolean,
): void {
	preference.choose(collapsed);
	void save(collapsed).catch(reportPaneLayoutUnsaved);
}

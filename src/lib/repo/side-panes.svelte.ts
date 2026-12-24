import type { Attachment } from "svelte/attachments";
import { showToast } from "../toast.svelte.js";
import { type FittedPane, fitPanes, type PaneFit } from "./pane-fit.js";
import { PaneSizing } from "./pane-sizing.js";

const SIDEBAR = { floor: 80, ceiling: 600 };
const REVIEW_LIST_FLOOR = 200;
// The narrowest a version's subject, author and date still read in.
const HISTORY_LIST_FLOOR = 280;
const DETAIL_PANE = { floor: 200, ceiling: 700 };
// Room for the diff toolbar's compact controls beside a file name.
const CENTER_FLOOR = 400;

/**
 * Which side panes the window draws beside the center: review mode has no
 * detail pane, and the rebase editor no sidebar.
 */
export type SidePaneView = "main" | "review" | "rebase";

/** A side pane's width and collapse, as the user set them and as they are kept. */
export interface SidePane {
	readonly width: () => number;
	readonly collapsed: () => boolean;
	readonly onwidthchange: (width: number) => void;
	readonly oncollapsedchange: (collapsed: boolean) => void;
	readonly store: (width: number) => void;
}

/**
 * Says a side pane's width or collapse could not be kept for the next launch.
 * Every pane save shows this one message, so a gesture that saves several
 * shows one toast.
 */
export function reportPaneLayoutUnsaved(): void {
	showToast("Could not save the side pane layout", "error");
}

/**
 * Says a side pane's saved width or collapse could not be read, so the pane
 * opens on its default. Every pane read shares this message, so a store that
 * fails them all shows one toast.
 */
export function reportPaneLayoutUnread(): void {
	showToast("Could not load the side pane layout", "error");
}

/** A side pane as the layout draws it, with the splitter controls that resize it. */
export class DrawnPane {
	constructor(
		private readonly sizing: PaneSizing,
		private readonly fitted: () => FittedPane,
	) {}

	get width(): number {
		return this.fitted().drawn;
	}

	get max(): number {
		return this.fitted().max;
	}

	step(delta: number): void {
		this.sizing.step(delta);
	}

	toggle(): void {
		this.sizing.toggle();
	}

	startResize(press: MouseEvent): void {
		this.sizing.startResize(press);
	}
}

interface SidePanesView {
	view(): SidePaneView;
	/** Whether the sidebar lists a file's history in place of what it holds,
	 *  which opens it while the history is listed. */
	listsHistory(): boolean;
	readonly sidebar: SidePane;
	readonly detailPane: SidePane;
}

/** The panes either side of the center. The main view stays laid out under the
 *  rebase editor, so it keeps a fit of its own and leaving the editor returns to
 *  the panes as they were drawn. */
export class SidePanes {
	// Unmeasured until the observer first reports, so nothing narrows the panes.
	#rowWidth = $state(Number.POSITIVE_INFINITY);

	readonly #mainFit = $derived.by(() =>
		this.#fit({ sidebar: true, detailPane: this.view.view() !== "review" }),
	);
	readonly #rebaseFit = $derived.by(() =>
		this.#fit({ sidebar: false, detailPane: true }),
	);
	readonly #shownFit = $derived.by(() =>
		this.view.view() === "rebase" ? this.#rebaseFit : this.#mainFit,
	);

	readonly #sidebarSizing: PaneSizing;
	readonly #detailSizing: PaneSizing;
	readonly sidebar: DrawnPane;
	readonly detailPane: DrawnPane;
	/** The detail pane beside the rebase editor. */
	readonly rebaseDetailPane: DrawnPane;

	constructor(private readonly view: SidePanesView) {
		this.#sidebarSizing = new PaneSizing({
			...view.sidebar,
			splitterEdge: "right",
			floor: () => this.#sidebarFloor(),
			max: () => this.#mainFit.left.max,
			drawn: () => this.#mainFit.left.drawn,
			beforeresize: () => this.#adoptDrawnWidths(),
		});
		this.#detailSizing = new PaneSizing({
			...view.detailPane,
			splitterEdge: "left",
			floor: () => DETAIL_PANE.floor,
			max: () => this.#shownFit.right.max,
			drawn: () => this.#shownFit.right.drawn,
			beforeresize: () => this.#adoptDrawnWidths(),
		});
		this.sidebar = new DrawnPane(this.#sidebarSizing, () => this.#mainFit.left);
		this.detailPane = new DrawnPane(
			this.#detailSizing,
			() => this.#mainFit.right,
		);
		this.rebaseDetailPane = new DrawnPane(
			this.#detailSizing,
			() => this.#rebaseFit.right,
		);
	}

	/** Fits the panes to the width of the row they and the center share. */
	readonly observeRow: Attachment<HTMLElement> = (row) => {
		const observer = new ResizeObserver((entries) => {
			for (const entry of entries) this.#rowWidth = entry.contentRect.width;
		});
		observer.observe(row);
		return () => observer.disconnect();
	};

	#fit(shows: { sidebar: boolean; detailPane: boolean }): PaneFit {
		const { sidebar, detailPane } = this.view;
		const sidebarOpen = this.view.listsHistory() || !sidebar.collapsed();
		return fitPanes({
			rowWidth: this.#rowWidth,
			centerFloor: CENTER_FLOOR,
			left: {
				width: sidebar.width(),
				floor: this.#sidebarFloor(),
				ceiling: SIDEBAR.ceiling,
				open: shows.sidebar && sidebarOpen,
			},
			right: {
				width: detailPane.width(),
				floor: DETAIL_PANE.floor,
				ceiling: DETAIL_PANE.ceiling,
				open: shows.detailPane && !detailPane.collapsed(),
			},
		});
	}

	#sidebarFloor(): number {
		if (this.view.listsHistory()) return HISTORY_LIST_FLOOR;

		return this.view.view() === "review" ? REVIEW_LIST_FLOOR : SIDEBAR.floor;
	}

	// Both panes adopt their drawn widths from one fit, read before either
	// adopts, since adopting one re-fits the other.
	#adoptDrawnWidths(): void {
		const { left, right } = this.#shownFit;
		const view = this.view.view();
		if (view !== "rebase") this.#sidebarSizing.adopt(left.drawn);
		if (view !== "review") this.#detailSizing.adopt(right.drawn);
	}
}

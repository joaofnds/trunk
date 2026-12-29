import type { SidePane } from "../../lib/repo/pane-sizing.js";
import type { WindowPanes } from "../../lib/repo/side-panes.svelte.js";

interface PaneAsSet {
	readonly width?: number;
	readonly collapsed?: boolean;
}

export interface PanesAsSet {
	readonly sidebar?: PaneAsSet;
	readonly detailPane?: PaneAsSet;
}

class FakePane implements SidePane {
	#width: number;
	#collapsed: boolean;
	keptWidth: number | null = null;

	constructor(
		{ width, collapsed }: Required<PaneAsSet>,
		private readonly onchange: (change: string) => void,
	) {
		this.#width = $state(width);
		this.#collapsed = $state(collapsed);
	}

	get asSet(): Required<PaneAsSet> {
		return { width: this.#width, collapsed: this.#collapsed };
	}

	get width(): number {
		return this.#width;
	}

	get collapsed(): boolean {
		return this.#collapsed;
	}

	resize(width: number): void {
		this.#width = width;
		this.onchange(`width ${width}`);
	}

	keepWidth(): void {
		this.keptWidth = this.#width;
	}

	setCollapsed(collapsed: boolean): void {
		this.#collapsed = collapsed;
		this.onchange(`collapsed ${collapsed}`);
	}
}

export class FakePanes implements WindowPanes {
	readonly changes: string[] = [];
	readonly sidebar: FakePane;
	readonly detailPane: FakePane;

	constructor({ sidebar, detailPane }: PanesAsSet = {}) {
		this.sidebar = new FakePane(
			{ width: 200, collapsed: false, ...sidebar },
			(change) => this.changes.push(`sidebar ${change}`),
		);
		this.detailPane = new FakePane(
			{ width: 300, collapsed: false, ...detailPane },
			(change) => this.changes.push(`detail pane ${change}`),
		);
	}
}

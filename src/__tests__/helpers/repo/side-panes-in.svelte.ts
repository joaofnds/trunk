import { tick } from "svelte";
import {
	SidePanes,
	type SidePaneView,
} from "../../../lib/repo/side-panes.svelte.js";
import { FakePanes } from "../fake-panes.svelte.js";
import { reportWidthOf } from "../fake-resize-observer.js";

interface Panes {
	readonly view: SidePaneView;
	readonly rowWidth: number;
	readonly sidebarWidth: number;
	readonly detailPaneWidth: number;
	readonly sidebarCollapsed?: boolean;
}

export async function sidePanesIn(panes: Panes) {
	const row = document.createElement("main");
	reportWidthOf((target) => target === row, panes.rowWidth);
	const set = new FakePanes({
		sidebar: {
			width: panes.sidebarWidth,
			collapsed: panes.sidebarCollapsed ?? false,
		},
		detailPane: { width: panes.detailPaneWidth },
	});
	const shown = $state({ view: panes.view, history: false });
	const sidePanes = new SidePanes({
		view: () => shown.view,
		listsHistory: () => shown.history,
		panes: set,
	});

	sidePanes.observeRow(row);
	await tick();

	return {
		set,
		sidePanes,
		show: (view: SidePaneView) => {
			shown.view = view;
		},
		setListsHistory: (lists: boolean) => {
			shown.history = lists;
		},
	};
}

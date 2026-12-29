import { PaneSizing } from "../../../lib/repo/pane-sizing.js";

interface Layout {
	readonly collapsed?: boolean;
	readonly room?: number;
	readonly drawnUpTo?: number;
}

export function sidebarAt(width: number, layout: Layout = {}) {
	const pane = { width, collapsed: layout.collapsed ?? false };
	const stored: number[] = [];
	const collapses: boolean[] = [];
	const drawn = () =>
		Math.min(pane.width, layout.drawnUpTo ?? Number.POSITIVE_INFINITY);
	const sizing: PaneSizing = new PaneSizing({
		pane: {
			get width() {
				return pane.width;
			},
			get collapsed() {
				return pane.collapsed;
			},
			resize: (next) => {
				pane.width = next;
			},
			keepWidth: () => stored.push(pane.width),
			setCollapsed: (next) => {
				collapses.push(next);
				pane.collapsed = next;
			},
		},
		splitterEdge: "right",
		floor: () => 80,
		max: () => Math.min(600, layout.room ?? Number.POSITIVE_INFINITY),
		drawn,
		beforeresize: () => sizing.adopt(drawn()),
	});
	const stepBy = (deltas: readonly number[]) => {
		for (const delta of deltas) sizing.step(delta);
	};

	return { pane, stored, collapses, sizing, stepBy };
}

export function grabAt(clientX: number) {
	return new MouseEvent("mousedown", { clientX, cancelable: true });
}

export function dragTo(clientX: number) {
	window.dispatchEvent(new MouseEvent("mousemove", { clientX }));
}

export function letGo() {
	window.dispatchEvent(new MouseEvent("mouseup"));
}

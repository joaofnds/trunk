import { ROW_HEIGHT } from "../../lib/chrome-heights.js";
import { stubVirtualListLayout } from "./virtual-list-layout.js";

export const WINDOW_HEIGHT = 200;

export function layOutWindow({ viewportHeight = WINDOW_HEIGHT } = {}): void {
	stubVirtualListLayout({ viewportHeight });
}

export function followScrolls(viewport: HTMLElement): void {
	viewport.scrollTo = (options?: ScrollToOptions | number, y?: number) => {
		const top = typeof options === "number" ? y : options?.top;
		if (top === undefined) return;

		viewport.scrollTop = top;
		viewport.dispatchEvent(new Event("scroll"));
	};
}

export function centreOf(row: number): number {
	return row * ROW_HEIGHT - WINDOW_HEIGHT / 2 + ROW_HEIGHT / 2;
}

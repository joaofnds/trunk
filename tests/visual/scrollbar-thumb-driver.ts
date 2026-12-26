import type { Locator, Page } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import { THUMB_CLASS } from "../../src/lib/scroll/scrollbar-thumb.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { Scene } from "./scene.js";
import { tokenColor } from "./token-color.js";
import { openUnstagedFile } from "./unstaged-file.js";

export function scrollingDiff(
	repo: RepoSpec,
	file: string,
): Scene<ScrollingPane> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await openUnstagedFile(app.page, file, signal);
		const pane = app.page.locator(DIFF_VIEWPORT);
		await pane.locator("[data-code-line]").first().waitFor({ signal });

		return new ScrollingPane(app.page, pane);
	};
}

interface PaintedThumb {
	readonly thickness: number;
	readonly fromEdge: number;
	readonly takesPress: boolean;
	readonly color: string;
	readonly roomTaken: number;
}

class ScrollingPane {
	constructor(
		private readonly page: Page,
		private readonly pane: Locator,
	) {}

	/** Measured in the task the thumb appears in, since it goes away again
	 *  shortly after the scrolling stops. */
	thumbWhileScrolling(axis: "vertical" | "horizontal"): Promise<PaintedThumb> {
		return this.pane.evaluate(
			(pane: HTMLElement, { axis, thumbClass }) =>
				new Promise<PaintedThumb>((measured) => {
					const measure = new MutationObserver(() => {
						const thumb = document.querySelector(
							`.${thumbClass}[data-axis="${axis}"]`,
						);
						if (!thumb) return;

						measure.disconnect();
						const box = thumb.getBoundingClientRect();
						const edge = pane.getBoundingClientRect();
						const shared = {
							takesPress:
								document.elementFromPoint(
									box.left + box.width / 2,
									box.top + box.height / 2,
								) === thumb,
							color: getComputedStyle(thumb).backgroundColor,
						};
						measured(
							axis === "vertical"
								? {
										...shared,
										thickness: box.width,
										fromEdge: edge.right - box.right,
										roomTaken: pane.offsetWidth - pane.clientWidth,
									}
								: {
										...shared,
										thickness: box.height,
										fromEdge: edge.bottom - box.bottom,
										roomTaken: pane.offsetHeight - pane.clientHeight,
									},
						);
					});
					measure.observe(document.body, { childList: true });
					pane.scrollBy(axis === "vertical" ? { top: 100 } : { left: 100 });
				}),
			{ axis, thumbClass: THUMB_CLASS },
		);
	}

	thumbColor(): Promise<string> {
		return tokenColor(this.page, "--color-scrollbar-thumb");
	}

	nativeScrollbar(): Promise<string> {
		return this.pane.evaluate(
			(pane) => getComputedStyle(pane, "::-webkit-scrollbar").display,
		);
	}
}

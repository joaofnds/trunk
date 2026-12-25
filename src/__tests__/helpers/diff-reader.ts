import { fireEvent } from "@testing-library/svelte";
import type { DiffSettings } from "../../lib/diff/diff-preferences.svelte.js";
import { preferencesWith } from "./diff-preferences.js";
import type { DiffViewerProps } from "./diff-viewer.js";
import { showDiffViewer } from "./diff-viewer.js";
import { repliesShown } from "./replies-shown.js";

export class DiffReader {
	private constructor(
		private readonly shown: Awaited<ReturnType<typeof showDiffViewer>>,
	) {}

	static async open(props: Partial<DiffViewerProps>): Promise<DiffReader> {
		return new DiffReader(await showDiffViewer(props));
	}

	get viewport(): HTMLElement {
		return this.#find(".exact-virtual-viewport");
	}

	get top(): number {
		return this.viewport.scrollTop;
	}

	get contentHeight(): number {
		return Number.parseFloat(this.#find(".exact-virtual-content").style.height);
	}

	async scrollTo(top: number): Promise<void> {
		await fireEvent.scroll(this.viewport, { target: { scrollTop: top } });
	}

	async given(props: Partial<DiffViewerProps>): Promise<void> {
		await this.shown.rerender(props);
		await repliesShown();
	}

	async prefer(changed: Partial<DiffSettings>): Promise<void> {
		await this.given({ preferences: preferencesWith(changed) });
	}

	#find(selector: string): HTMLElement {
		const element = this.shown.container.querySelector<HTMLElement>(selector);
		if (!element) throw new Error(`no ${selector} in the diff`);

		return element;
	}
}

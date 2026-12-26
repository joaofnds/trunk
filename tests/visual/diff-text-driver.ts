import type { Locator, Page } from "playwright";
import type { AppPage } from "./app-page.js";
import { CodeComments } from "./code-comments-driver.js";
import { CodeLayout } from "./code-layout-driver.js";
import { CodeSelection } from "./code-selection-driver.js";
import { chooseFromMore } from "./more-menu.js";
import { PointedLine } from "./pointed-line-driver.js";
import {
	type ProseSelection,
	selectProse,
	tripleClick,
} from "./text-selection.js";

export type DiffTextView = "inline" | "split" | "file" | "commit";

export class DiffTextDriver {
	readonly selection: CodeSelection;
	readonly pointedLine: PointedLine;
	readonly comments: CodeComments;
	readonly layout: CodeLayout;
	private readonly page: Page;

	constructor(
		private readonly app: AppPage,
		private readonly viewport: Locator,
		private readonly signal: AbortSignal,
		private readonly wrapControl: "more" | "toggle" = "more",
	) {
		this.page = app.page;
		this.selection = new CodeSelection(app.page, viewport, signal);
		this.pointedLine = new PointedLine(app.page, viewport, signal);
		this.comments = new CodeComments(app.page, viewport, signal);
		this.layout = new CodeLayout(viewport, signal);
	}

	windowFocus(focused: boolean) {
		return this.app.emit(focused ? "tauri://focus" : "tauri://blur");
	}

	async wrap() {
		if (this.wrapControl === "more") {
			await chooseFromMore(this.page, "Wrap lines", this.signal);
		} else {
			await this.page
				.getByRole("button", { name: "Toggle word wrap", exact: true })
				.click({ signal: this.signal });
		}
		await this.viewport.evaluate(
			async (viewport) => {
				const line = viewport.querySelector("[data-code-line]");
				if (!line) throw new Error("the diff shows no line of code");

				while (getComputedStyle(line).textWrapMode !== "wrap") {
					await new Promise(requestAnimationFrame);
				}
			},
			undefined,
			{ signal: this.signal },
		);
	}

	selectProse(text: string): Promise<ProseSelection> {
		return selectProse(
			this.page,
			this.page.getByText(text, { exact: true }).first(),
			this.signal,
		);
	}

	tripleClickProse(text: string): Promise<string> {
		return tripleClick(
			this.page,
			this.viewport.getByText(text, { exact: true }).first(),
			this.signal,
		);
	}
}

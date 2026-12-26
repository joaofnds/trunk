import type { Locator, Page } from "playwright";
import type { AppPage } from "./app-page.js";
import { CodeComments } from "./code-comments-driver.js";
import { CodeLayout } from "./code-layout-driver.js";
import { codeLine } from "./code-lines.js";
import { CodeSelection } from "./code-selection-driver.js";
import { chooseFromMore } from "./more-menu.js";
import { PointedLine } from "./pointed-line-driver.js";
import {
	dragAcross,
	type ProseSelection,
	selectAll,
	selectedText,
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
		return selectProse(this.page, this.prose(text), this.signal);
	}

	/** Everything Select All takes after a press in `line`. */
	async selectAllFrom(line: string): Promise<string> {
		await codeLine(this.viewport, line).click({ signal: this.signal });
		await selectAll(this.page);

		return this.selection.copy();
	}

	/** Everything Select All takes after a press in the prose. */
	async selectAllFromProse(text: string): Promise<string> {
		await this.prose(text).click({ signal: this.signal });
		await selectAll(this.page);

		return selectedText(this.page);
	}

	async dragIntoProse(line: string, text: string): Promise<string> {
		await dragAcross(
			this.page,
			{ from: codeLine(this.viewport, line), to: this.prose(text) },
			this.signal,
		);

		return this.selection.copy();
	}

	async dragFromProse(text: string, line: string): Promise<string> {
		await dragAcross(
			this.page,
			{ from: this.prose(text), to: codeLine(this.viewport, line) },
			this.signal,
		);

		return this.selection.copy();
	}

	async dragIntoIncoming(line: string, incoming: string): Promise<string> {
		const pane = this.page.getByRole("region", {
			name: "Incoming (Theirs)",
			exact: true,
		});
		await dragAcross(
			this.page,
			{
				from: codeLine(this.viewport, line),
				to: codeLine(pane, incoming),
			},
			this.signal,
		);

		return this.selection.copy();
	}

	tripleClickProse(text: string): Promise<string> {
		return tripleClick(
			this.page,
			this.viewport.getByText(text, { exact: true }).first(),
			this.signal,
		);
	}

	private prose(text: string): Locator {
		return this.page.getByText(text, { exact: true }).first();
	}
}

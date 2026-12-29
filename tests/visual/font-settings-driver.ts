import type { Page } from "playwright";
import { DIFF_CONTENT } from "../../src/__tests__/helpers/diff-parts.js";
import { GRAPH_PILLS } from "../../src/__tests__/helpers/graph-layers.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import { chooseFromMore } from "./more-menu.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

export function fontSettings(repo: RepoSpec): Scene<FontSettingsDriver> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);

		return new FontSettingsDriver(app.page, signal);
	};
}

class FontSettingsDriver {
	constructor(
		private readonly page: Page,
		private readonly signal: AbortSignal,
	) {}

	async choose(role: string, family: string): Promise<void> {
		const options = { signal: this.signal };

		await this.page.keyboard.press("Meta+,");
		const settings = this.page.getByRole("dialog", { name: "Settings" });

		await settings
			.getByRole("option", { name: "Fonts", exact: true })
			.click(options);
		await settings
			.getByRole("button", { name: `${role} font: Default`, exact: true })
			.click(options);

		await this.page
			.getByRole("combobox", { name: "Find a font" })
			.fill(family, options);
		await this.page
			.getByRole("option", { name: family, exact: true })
			.click(options);

		await settings.getByRole("button", { name: "Close" }).click(options);
	}

	labelRoom(): Promise<{ label: string; spare: number }[]> {
		return this.page.locator(GRAPH_PILLS).evaluate(
			(pills) =>
				Array.from(
					pills.querySelectorAll<HTMLElement>("foreignObject > span"),
				).map((span) => {
					const text = document.createRange();
					text.selectNodeContents(span);
					const room = span.getBoundingClientRect().width;

					return {
						label: span.textContent ?? "",
						spare: Math.floor(room - text.getBoundingClientRect().width),
					};
				}),
			undefined,
			{ signal: this.signal },
		);
	}

	async openWrapped(file: string): Promise<void> {
		await openUnstagedFile(this.page, file, this.signal);
		await chooseFromMore(this.page, "Wrap Lines", this.signal);
	}

	roomPastLastLine(): Promise<number> {
		return this.page.locator(DIFF_CONTENT).evaluate(
			(content) => {
				const last = Array.from(
					content.querySelectorAll("[data-code-line]"),
				).at(-1);
				if (!last) throw new Error("The open diff shows no line.");

				return Math.round(
					content.getBoundingClientRect().bottom -
						last.getBoundingClientRect().bottom,
				);
			},
			undefined,
			{ signal: this.signal },
		);
	}
}

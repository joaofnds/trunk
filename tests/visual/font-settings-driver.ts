import type { Page } from "playwright";

/** Chooses fonts in Settings while views are open under it, and reads how well
 *  those views fit the text they then draw. */
export class FontSettingsDriver {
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

	/** Each branch label of the graph, and how much wider than its text the room
	 *  kept for it is, in whole pixels. A negative one cuts the text off. */
	labelRoom(): Promise<{ label: string; spare: number }[]> {
		return this.page.locator(".overlay-pills").evaluate(
			(pills) =>
				[...pills.querySelectorAll<HTMLElement>("foreignObject > span")].map(
					(span) => {
						const text = document.createRange();
						text.selectNodeContents(span);
						const room = span.getBoundingClientRect().width;
						return {
							label: span.textContent ?? "",
							spare: Math.floor(room - text.getBoundingClientRect().width),
						};
					},
				),
			undefined,
			{ signal: this.signal },
		);
	}

	/** Opens `file` with its lines wrapped. */
	async openWrapped(file: string): Promise<void> {
		const options = { signal: this.signal };
		await this.page
			.getByTestId("staging-unstaged-section")
			.getByTitle(file, { exact: true })
			.click(options);
		await this.page.getByTitle("Toggle word wrap").click(options);
	}

	/** The room the open diff keeps past the end of its last line, in whole
	 *  pixels. A negative one leaves the end of the file out of reach. */
	roomPastLastLine(): Promise<number> {
		return this.page.locator(".exact-virtual-content").evaluate(
			(content) => {
				const last = [...content.querySelectorAll("[data-code-line]")].at(-1);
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

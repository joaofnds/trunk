import type { Locator } from "playwright";
import { ONE_COMMIT } from "../app/drivers/one-commit.js";
import type { AppPage } from "./app-page.js";
import type { Scene } from "./scene.js";
import { painted } from "./settle.js";

/** The app after it found version 2.0.0, with its update button in the title
 *  bar and the panel closed. */
export const updateFound: Scene<UpdatePanel> = async (app, signal) => {
	await app.openRepository(ONE_COMMIT, signal);
	await app.announceUpdate({
		phase: "available",
		current_version: "1.0.0",
		version: "2.0.0",
		notes: null,
		message: null,
		downloaded: 0,
		total: null,
		eligible: true,
	});
	const update = new UpdatePanel(app);
	await update.button.waitFor({ signal });

	return update;
};

class UpdatePanel {
	readonly button: Locator;
	readonly panel: Locator;

	constructor(private readonly app: AppPage) {
		this.button = app.page.getByRole("button", {
			name: "Download update 2.0.0",
		});
		this.panel = app.page.getByRole("region", { name: "Trunk updates" });
	}

	/** Presses a key and names what then holds the focus. WebKit's plain Tab
	 *  passes over buttons and links, and Option-Tab stops at both. */
	async focusAfter(key: "Alt+Tab" | "Alt+Shift+Tab"): Promise<string> {
		await this.app.page.keyboard.press(key);
		return this.app.page.evaluate(() => {
			const focused = document.activeElement;
			return (
				focused?.getAttribute("aria-label") ??
				focused?.textContent?.trim() ??
				""
			);
		});
	}

	/** The window hears that it was resized in the frame after it was. */
	async resize(width: number, height: number): Promise<void> {
		await this.app.resize(width, height);
		await painted(this.app.page);
	}
}

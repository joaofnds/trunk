import type { Locator } from "playwright";
import type { FileLabelStyle } from "../../src/lib/command-replies.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import type { Scene } from "./scene.js";

const FILE = "src/ConversationParticipantsWithUnreadRepliesList.svelte";

const CHANGED: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: "base\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: FILE, content: "change\n" },
	],
};

const DRAWN_IN = {
	"filename-first": "path-leaf",
	"full-path": "path-full",
} as const satisfies Readonly<Record<FileLabelStyle, string>>;

/** The diff of a file whose name is too long for a narrow window. */
export function longNamedDiff(style: FileLabelStyle): Scene<FileNamesDriver> {
	return async (app, signal) => {
		await app.openRepository(CHANGED, signal);
		await app.labelFiles(style);
		await app.page.getByTestId("staging-file").click({ signal });

		return new FileNamesDriver(app, signal, style);
	};
}

class FileNamesDriver {
	readonly #name: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
		style: FileLabelStyle,
	) {
		this.#name = app.page.getByTestId("diff-path").getByTestId(DRAWN_IN[style]);
	}

	/** What the diff's header draws of the file's name where it cuts it, in a narrow
	 *  window, and what it shows once it has room to spare. */
	async asItGrows(): Promise<{ cut: string | null; whole: string | null }> {
		const signal = this.signal;
		await this.app.resize(592, 480);
		await this.app.idle(signal);
		const cut = await this.#name
			.getByTestId("name-cut")
			.textContent({ signal });

		await this.app.resize(1600, 800);
		await this.app.idle(signal);
		const whole = await this.#name.textContent({ signal });

		return { cut, whole };
	}
}

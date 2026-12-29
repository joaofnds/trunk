import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { openRendered } from "./rendered-markdown.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

export function openingFile(
	repo: RepoSpec,
	file: string,
	reducedMotion: "reduce" | "no-preference",
): Scene<LoadingMessageDriver> {
	return async (app, signal) => {
		await app.page.emulateMedia({ reducedMotion });
		await app.openRepository(repo, signal);
		const release = app.holdNext("diff_unstaged");
		await openUnstagedFile(app.page, file, signal);

		const message = app.page.getByText("Loading diff…");

		return new LoadingMessageDriver(message, release, signal);
	};
}

export function openingDocument(
	repo: RepoSpec,
	file: string,
): Scene<LoadingMessageDriver> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		const release = app.holdNext("render_markdown_diff");
		await openRendered(app.page, file, signal);

		// The file's own message reads the same and may still be on its way out.
		const message = app.page
			.getByTestId("rendered-diff")
			.getByText("Loading diff…");

		return new LoadingMessageDriver(message, release, signal);
	};
}

export function openingHistory(
	repo: RepoSpec,
	file: string,
): Scene<LoadingMessageDriver> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		await openUnstagedFile(app.page, file, signal);
		const release = app.holdNext("file_history");
		await app.page
			.getByRole("button", { name: "File history", exact: true })
			.click({ signal });

		const message = app.page.getByText("Reading the file's history…");

		return new LoadingMessageDriver(message, release, signal);
	};
}

export function openingRepository(repo: RepoSpec): Scene<LoadingMessageDriver> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		const release = app.holdNext("get_commit_graph");
		await app.page.reload({ signal });

		const rows = app.page.getByTestId("graph-loading");

		return new LoadingMessageDriver(rows, release, signal);
	};
}

export function openingSettings(repo: RepoSpec): Scene<LoadingMessageDriver> {
	return async (app, signal) => {
		await app.openRepository(repo, signal);
		const release = app.holdNext("sharing_state");
		await app.page.keyboard.press("Meta+,");

		const message = app.page.getByText("Reading how sharing stands…");

		return new LoadingMessageDriver(message, release, signal);
	};
}

class LoadingMessageDriver {
	constructor(
		private readonly message: Locator,
		private readonly release: () => void,
		private readonly signal: AbortSignal,
	) {}

	/** How opaque the message is that long after it came, as the page draws it. */
	opacityAfter(milliseconds: number): Promise<number> {
		return this.message.evaluate(
			(message: HTMLElement, milliseconds) => {
				if (!message.isConnected) {
					throw new Error("the message left the page before it was measured");
				}

				let opacity = 1;
				for (
					let element: HTMLElement | null = message;
					element;
					element = element.parentElement
				) {
					element.style.animation = "none";
					element.getAnimations();
					element.style.animation = "";
					for (const motion of element.getAnimations()) {
						motion.currentTime = milliseconds;
					}
					opacity *= Number(getComputedStyle(element).opacity);
				}

				return opacity;
			},
			milliseconds,
			{ signal: this.signal },
		);
	}

	async finishLoading(): Promise<void> {
		this.release();
		await this.message.waitFor({ state: "detached", signal: this.signal });
	}
}

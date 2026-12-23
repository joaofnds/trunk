import type { Locator, Page } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { DiffTextDriver, type DiffTextView } from "./diff-text-driver.js";
import { commentOnHunk } from "./inline-review-driver.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

/** The code of `file` in the diff `view` draws. */
export function diffText(
	repo: RepoSpec,
	file: string,
	view: DiffTextView,
): Scene<DiffTextDriver> {
	return async (app, signal) => {
		await app.resize(1200, 800);
		await app.openRepository(repo, signal);
		await OPENERS[view](app.page, repo, file, signal);

		const viewport = app.page.locator(
			view === "file"
				? ".full-file .exact-virtual-viewport"
				: ".exact-virtual-viewport",
		);
		return codeIn(app, viewport, signal);
	};
}

/** The code excerpt the Review panel's card shows for a comment on the first
 *  hunk of `file`. */
export function reviewExcerpt(
	repo: RepoSpec,
	file: string,
): Scene<DiffTextDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		await app.openRepository(repo, signal);
		await openUnstagedFile(page, file, signal);
		await commentOnHunk(
			page.locator(".exact-virtual-viewport"),
			"Root comment",
			signal,
		);
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });

		return codeIn(app, page.locator(".comment-card-diff").first(), signal);
	};
}

/** The code of the Current side in the merge editor open on `file`. */
export function mergeText(
	repository: string,
	file: string,
): Scene<DiffTextDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		await app.openRepository(repository, signal);
		await page
			.getByTestId("staging-file")
			.getByTitle(file, { exact: true })
			.click({ signal });
		const current = page.getByRole("region", {
			name: "Current (Ours)",
			exact: true,
		});

		return codeIn(app, current, signal, "toggle");
	};
}

type Opener = (
	page: Page,
	repo: RepoSpec,
	file: string,
	signal: AbortSignal,
) => Promise<void>;

const OPENERS: Readonly<Record<DiffTextView, Opener>> = {
	inline: (page, _, file, signal) => openUnstagedFile(page, file, signal),
	split: async (page, _, file, signal) => {
		await openUnstagedFile(page, file, signal);
		await page.getByTitle("Side-by-side view").click({ signal });
	},
	file: async (page, _, file, signal) => {
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });
		await page
			.getByRole("button", { name: "Comment on a file…" })
			.click({ signal });
		await page.getByRole("option", { name: file }).click({ signal });
	},
	commit: async (page, repo, file, signal) => {
		await page
			.getByRole("option", { name: lastCommitMessage(repo) })
			.first()
			.click({ signal });
		await page.getByTitle(file, { exact: true }).first().click({ signal });
	},
};

function lastCommitMessage(repo: RepoSpec): string {
	const commit = repo.steps.findLast((step) => step.step === "commit");
	if (commit?.step !== "commit")
		throw new Error("A commit view needs a repository that ends in a commit.");

	return commit.message;
}

/** Drives the code in `viewport` once its first line draws. */
async function codeIn(
	app: AppPage,
	viewport: Locator,
	signal: AbortSignal,
	wrapControl?: "more" | "toggle",
): Promise<DiffTextDriver> {
	await viewport.locator("[data-code-line]").first().waitFor({ signal });

	return new DiffTextDriver(
		app.page,
		viewport,
		signal,
		(event) => app.emit(event),
		wrapControl,
	);
}

import type { Locator, Page } from "playwright";
import { DIFF_VIEWPORT } from "../../src/__tests__/helpers/diff-parts.js";
import { EXCERPT } from "../../src/__tests__/helpers/thread-parts.js";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { byTooltip } from "./by-tooltip.js";
import { DiffTextDriver, type DiffTextView } from "./diff-text-driver.js";
import { commentOnHunk } from "./inline-review-driver.js";
import type { Scene } from "./scene.js";
import { openUnstagedFile } from "./unstaged-file.js";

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
			view === "file" ? `[data-pane="full"] ${DIFF_VIEWPORT}` : DIFF_VIEWPORT,
		);

		return codeIn(app, viewport, signal);
	};
}

export function reviewExcerpt(
	repo: RepoSpec,
	file: string,
): Scene<DiffTextDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		await app.openRepository(repo, signal);
		await openUnstagedFile(page, file, signal);
		await commentOnHunk(page.locator(DIFF_VIEWPORT), "Root comment", signal);
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });

		return codeIn(app, page.locator(EXCERPT).first(), signal);
	};
}

export function mergeText(
	repository: string,
	file: string,
): Scene<DiffTextDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		await app.openRepository(repository, signal);
		await byTooltip(page.getByTestId("staging-file"), file).click({ signal });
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
		await page
			.getByRole("button", { name: "Side-by-side view", exact: true })
			.click({ signal });
	},
	file: async (page, _, file, signal) => {
		await page
			.getByRole("button", { name: "Review", exact: true })
			.click({ signal });
		await page
			.getByRole("button", { name: "Comment on a File…" })
			.click({ signal });
		await page.getByRole("option", { name: file }).click({ signal });
	},
	commit: async (page, repo, file, signal) => {
		await page
			.getByRole("option", { name: lastCommitMessage(repo) })
			.first()
			.click({ signal });
		await byTooltip(page, file).first().click({ signal });
	},
};

function lastCommitMessage(repo: RepoSpec): string {
	const commit = repo.steps.findLast((step) => step.step === "commit");
	if (commit?.step !== "commit") {
		throw new Error("A commit view needs a repository that ends in a commit.");
	}

	return commit.message;
}

async function codeIn(
	app: AppPage,
	viewport: Locator,
	signal: AbortSignal,
	wrapControl?: "more" | "toggle",
): Promise<DiffTextDriver> {
	await viewport.locator("[data-code-line]").first().waitFor({ signal });

	return new DiffTextDriver(app, viewport, signal, wrapControl);
}

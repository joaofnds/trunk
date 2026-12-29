import { fireEvent, screen } from "@testing-library/svelte";
import { vi } from "vitest";
import type { DiffRequestOptions } from "../../../lib/command-arguments.js";
import type { FileDiff } from "../../../lib/command-replies.js";
import { makeCommit } from "../factories.js";
import { graphOf } from "../graph-commits.js";
import { inShownTab } from "../in-shown-tab.js";
import { listedFile } from "../listed-file.js";
import { repliesShown } from "../replies-shown.js";
import { detailFor, loadedFile } from "../repo-view-host.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

interface DiffRequest {
	readonly path: string;
	readonly options: DiffRequestOptions;
}

interface OneFileCommit {
	readonly oid: string;
	readonly file: string;
}

export class OneFileCommits {
	private readonly byPath = new Map<string, OneFileCommit>();
	private readonly requested: DiffRequest[] = [];
	private unanswered: boolean | null = null;

	constructor(host: RepositoryReadHost) {
		host.answers("get_commit_graph", ({ path }) => this.graphOf(path));
		host.answers("get_commit_detail", ({ oid }) => detailFor(oid));
		host.seedResponse("commit_stat", {
			files_changed: 1,
			insertions: 1,
			deletions: 0,
		});
		host.answers("list_commit_files", ({ path }) =>
			this.commitsIn(path).map(({ file }) => listedFile(file)),
		);
		host.answers("diff_commit_file", ({ path, filePath, options }) =>
			this.diff(path, String(filePath), options),
		);
	}

	seed(path: string, oid: string, file: string): void {
		this.byPath.set(path, { oid, file });
	}

	leaveFullFilesUnanswered(): void {
		this.unanswered = true;
	}

	leaveHunksUnanswered(): void {
		this.unanswered = false;
	}

	answerEveryDiff(): void {
		this.unanswered = null;
	}

	repositoriesAskedFor(
		matches: (options: DiffRequestOptions) => boolean,
	): readonly string[] {
		return this.requested
			.filter(({ options }) => matches(options))
			.map(({ path }) => path);
	}

	private commitsIn(path: string): readonly OneFileCommit[] {
		const commit = this.byPath.get(path);

		return commit ? [commit] : [];
	}

	private graphOf(path: string) {
		const commits = this.commitsIn(path).map(({ oid }) =>
			makeCommit({ oid, summary: `${path} commit` }),
		);

		return graphOf(commits, { max_columns: commits.length, has_more: false });
	}

	private diff(
		path: string,
		file: string,
		options: DiffRequestOptions,
	): FileDiff | Promise<FileDiff> {
		this.requested.push({ path, options });
		if (this.unanswered === options.showFullFile) return new Promise(() => {});

		return {
			...loadedFile(file, `${options.showFullFile ? "FULL" : "HUNK"} ${path}`),
			path: file,
		};
	}
}

export async function openDiffOf(file: string): Promise<void> {
	const rows = await screen.findAllByTestId("commit-row");
	await fireEvent.click(inShownTab(rows));
	await fireEvent.click(await screen.findByText(file));

	await vi.dynamicImportSettled();
	await repliesShown();
}

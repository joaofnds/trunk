import { fireEvent, screen, within } from "@testing-library/svelte";
import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import { makeCommit } from "./factories.js";
import {
	clickCommit,
	detailFor,
	hunkless,
	loadedFile,
	type RepoViewHost,
} from "./repo-view-host.js";

/** One line of commits, newest first, each with the files it changes. */
type FilesByCommit = Readonly<Record<string, readonly string[]>>;

/** A history a test walks with a file's diff open. */
export class CommitHistory {
	readonly #files: FilesByCommit;

	private constructor(files: FilesByCommit) {
		this.#files = files;
	}

	static async open(
		host: RepoViewHost,
		files: FilesByCommit,
	): Promise<CommitHistory> {
		const history = new CommitHistory(files);
		host.answers("get_commit_detail", ({ oid }) =>
			history.#detail(String(oid)),
		);
		host.answers("list_commit_files", ({ oid }) =>
			history.#files[String(oid)].map(hunkless),
		);
		host.answers("diff_commit_file", ({ oid, filePath }) => [
			history.diff(String(filePath).replace(/\.txt$/, ""), String(oid)),
		]);
		host.seedResponse("commit_stat", {
			files_changed: 1,
			insertions: 1,
			deletions: 0,
		});
		await host.openRepository({
			commits: Object.keys(files).map((oid) =>
				makeCommit({ oid, summary: `${oid} change` }),
			),
		});

		return history;
	}

	/** The diff of `file` in the commit `oid`, whose only line is `<file> in <oid>`. */
	diff(file: string, oid: string): FileDiff {
		return loadedFile(file, `${file} in ${oid}`);
	}

	async openFile(file: string, oid: string): Promise<void> {
		await clickCommit(oid);
		await fireEvent.click(
			await within(await screen.findByTestId("commit-detail")).findByText(
				`${file}.txt`,
			),
		);
		await screen.findByText(`${file} in ${oid}`);
	}

	async stepToOlder(): Promise<void> {
		await fireEvent.click(
			await screen.findByRole("button", { name: "Go to older commit" }),
		);
	}

	#detail(oid: string): CommitDetail {
		const oids = Object.keys(this.#files);

		return {
			...detailFor(oid),
			parent_oids: oids.slice(oids.indexOf(oid) + 1).slice(0, 1),
		};
	}
}

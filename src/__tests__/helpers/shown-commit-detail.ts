import { render } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import CommitDetailPane from "../../components/commit/CommitDetail.svelte";
import type { CommitDetail } from "../../lib/command-replies.js";
import { changedFile } from "./changed-file.js";
import { clockContext } from "./clock-context.js";
import { repliesShown } from "./replies-shown.js";
import { commitOutsideReview } from "./review-props.js";

type CommitDetailProps = ComponentProps<typeof CommitDetailPane>;

export function aCommitDetail(
	overrides: Partial<CommitDetail> = {},
): CommitDetail {
	return {
		oid: "abc123def456",
		short_oid: "abc123d",
		summary: "fix: null check",
		body: null,
		message: "fix: null check",
		author_name: "Test User",
		author_email: "test@test.com",
		author_timestamp: 1700000000,
		committer_name: "Test User",
		committer_email: "test@test.com",
		committer_timestamp: 1700000000,
		parent_oids: ["parent1abc"],
		is_stash: false,
		...overrides,
	};
}

/** The pane that describes one commit, and what it asked for. The commit
 *  changes two files unless a test says otherwise. */
export class ShownCommitDetail {
	readonly navigated: string[] = [];
	readonly followed: string[] = [];
	readonly compared: string[] = [];
	closes = 0;
	readonly #view;

	private constructor(props: Partial<CommitDetailProps>) {
		this.#view = render(CommitDetailPane, {
			props: {
				...commitOutsideReview(),
				commitDetail: aCommitDetail(),
				fileDiffs: [
					changedFile([], "src/main.ts"),
					{ ...changedFile([], "src/lib/utils.ts"), status: "Added" },
				],
				selectedFile: null,
				repoPath: "/repo",
				treeViewEnabled: false,
				ontreeviewtoggle: () => {},
				onfileselect: () => {},
				onclose: () => {
					this.closes += 1;
				},
				onnavigate: (oid) => this.navigated.push(oid),
				onjump: (oid) => this.followed.push(oid),
				oncompareparent: (oid) => this.compared.push(oid),
				...props,
			},
			context: clockContext(),
		});
	}

	static async show(
		props: Partial<CommitDetailProps> = {},
	): Promise<ShownCommitDetail> {
		const shown = new ShownCommitDetail(props);
		await repliesShown();
		return shown;
	}

	async given(props: Partial<CommitDetailProps>): Promise<void> {
		await this.#view.rerender(props);
		await repliesShown();
	}
}

import { ReviewEditorStore } from "../../../lib/review/review-editors.svelte.js";
import { PATH } from "../changed-file.js";
import { shownAtOnce } from "../review/shown-at-once.js";
import { nonMergeCommit } from "./diff-panel-files.js";

const OTHER_COMMIT = { ...nonMergeCommit, oid: "other-commit" };

export function composersOnTwoCommits({ draft }: { readonly draft: string }) {
	const editors = new ReviewEditorStore(shownAtOnce);
	const composerOn = (commitOid: string) => {
		const composerTarget = {
			context: "normal" as const,
			kind: "commit" as const,
			commitOid,
			filePath: null,
		};

		return { composer: editors.composer(composerTarget, null), composerTarget };
	};
	const other = composerOn(OTHER_COMMIT.oid);
	other.composer.openDiff(
		{
			lines: {
				file_path: PATH,
				source: "Diff",
				side: "New",
				start_line: 2,
				end_line: 2,
			},
			cachedExcerpt: "+const x = 2;",
			wholeFile: false,
		},
		other.composerTarget,
	);
	other.composer.draft.write(draft);

	return {
		shown: {
			commitDetail: nonMergeCommit,
			review: composerOn(nonMergeCommit.oid),
		},
		other: { commitDetail: OTHER_COMMIT, review: other },
	};
}

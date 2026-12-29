import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { nonMergeCommit } from "../../__tests__/helpers/diff/diff-panel-files.js";
import { DraftHost } from "../../__tests__/helpers/diff/draft-host.js";
import {
	showCommitDiff,
	showDiff,
} from "../../__tests__/helpers/diff/shown-diff.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import DiffPanel from "./DiffPanel.svelte";

describe(DiffPanel, () => {
	describe("an unsent comment on a commit's lines", () => {
		beforeEach(async () => {
			DraftHost.untilTestEnds();
			const clock = new FakeScheduler();
			const view = await showCommitDiff({}, clock);

			await press("Comment hunk");
			await repliesShown();
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "half a thought" },
			});

			clock.flush();
			await repliesShown();
			view.unmount();
		});

		it("comes back on the same lines of that commit", async () => {
			await showCommitDiff();

			await press("Comment hunk");
			await repliesShown();

			expect(screen.getByRole("textbox")).toHaveValue("half a thought");
		});

		it("stays out of the same lines of another commit", async () => {
			await showCommitDiff({
				commitDetail: { ...nonMergeCommit, oid: "def456abc123" },
			});

			await press("Comment hunk");
			await repliesShown();

			expect(screen.getByRole("textbox")).toHaveValue("");
		});

		it("stays out of the same lines of an uncommitted change", async () => {
			await showDiff({ kind: "unstaged" });

			await press("Comment hunk");
			await repliesShown();

			expect(screen.getByRole("textbox")).toHaveValue("");
		});
	});
});

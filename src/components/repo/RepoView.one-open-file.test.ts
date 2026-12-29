import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	RepoViewFiles,
	unchangedFile,
} from "../../__tests__/helpers/repo/repo-view-files.js";
import { listed, loadedFile } from "../../__tests__/helpers/repo-view-host.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewFiles;

beforeEach(() => {
	host = RepoViewFiles.untilTestEnds();
	host.seedStatus({ unstaged: [listed("edited")] });
	host.seedResponse("diff_unstaged", loadedFile("edited", "edited content"));
});

describe(RepoView, () => {
	describe("a file opened over one that is shown as it is now", () => {
		beforeEach(async () => {
			const view = await host.openRepository({ reviewActive: true });
			await host.pickTrackedFile(
				unchangedFile({ name: "README", content: "the way it reads now" }),
			);
			await view.setReviewing(false);
		});

		it("gives way to the graph once an uncommitted file is closed", async () => {
			await fireEvent.click(screen.getByText("edited.txt"));
			await screen.findByText("edited content");

			await press("Close diff");

			expect(screen.queryByTestId("diff-toolbar")).toBeNull();
		});

		it("gives way to the graph once a commit's file is closed", async () => {
			await host.openFileOf("first");

			await press("Close diff");

			expect(screen.queryByTestId("diff-toolbar")).toBeNull();
		});

		it("gives way to the graph once a comparison's file is closed", async () => {
			await host.selectCommit("first");
			await host.compareCommit({ baseOid: "first", targetOid: "third" }, [
				listed("shared"),
			]);
			await host.openComparisonFile("shared", "compared content");

			await press("Close diff");

			expect(screen.queryByTestId("diff-toolbar")).toBeNull();
		});
	});
});

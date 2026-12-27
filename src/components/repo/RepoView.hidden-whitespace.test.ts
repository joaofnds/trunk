import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewFiles } from "../../__tests__/helpers/repo/repo-view-files.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewFiles;

const HIDDEN = { name: "1 whitespace change is hidden" };

beforeEach(() => {
	host = RepoViewFiles.untilTestEnds();
	const file = makeFile("notes.txt");
	host.answers("get_status", ({ ignoreWhitespace }) => ({
		unstaged: [
			ignoreWhitespace ? { ...file, hidden_whitespace_changes: 1 } : file,
		],
		staged: [],
		conflicted: [],
	}));
});

describe(RepoView, () => {
	describe("the changed files, once whitespace is ignored", () => {
		it("say what their diffs hide", async () => {
			await host.openRepository();
			await screen.findByText("notes.txt");

			host.diffPreferences.ignoreWhitespace.choose(true);
			await repliesShown();

			expect(screen.getByRole("img", HIDDEN)).toBeInTheDocument();
		});

		it("say it from the start where it was ignored before", async () => {
			host.diffPreferences.ignoreWhitespace.choose(true);

			await host.openRepository();

			expect(await screen.findByRole("img", HIDDEN)).toBeInTheDocument();
		});

		it("say nothing again once whitespace is shown", async () => {
			host.diffPreferences.ignoreWhitespace.choose(true);
			await host.openRepository();
			await screen.findByRole("img", HIDDEN);

			host.diffPreferences.ignoreWhitespace.choose(false);
			await repliesShown();

			expect(screen.queryByRole("img", HIDDEN)).toBeNull();
		});

		it("are read again in a background tab only when it is shown", async () => {
			const { rerender } = await host.openRepository();
			await screen.findByText("notes.txt");
			await rerender({ tabActive: false });
			host.diffPreferences.ignoreWhitespace.choose(true);
			await repliesShown();
			const inBackground = screen.queryByRole("img", HIDDEN);

			await rerender({ tabActive: true });
			await repliesShown();

			expect(inBackground).toBeNull();
			expect(screen.getByRole("img", HIDDEN)).toBeInTheDocument();
		});
	});
});

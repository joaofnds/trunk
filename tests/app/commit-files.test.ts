import { afterEach, expect, it } from "vitest";
import { git } from "./harness/git.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { commit, setupLookalikes } from "./histories/lookalike-names.js";

afterEach(teardown);

const EDITED_TWICE: RepoSpec = {
	steps: ["before", "middle", "after"].flatMap((text) => [
		{ step: "file" as const, path: "one.txt", content: `${text}\n` },
		{ step: "commit" as const, message: `write ${text}` },
	]),
};

it("keeps the file open while stepping to a newer commit", async () => {
	const app = await setup({ repo: EDITED_TWICE });
	await app.repo.open();
	await app.repo.selectCommit("write middle");
	await app.commitDetail.openFile("one.txt");
	await waitFor("the middle commit's diff", () =>
		app.staging.addedLines().includes("middle"),
	);

	await app.commitDetail.stepToNewer();

	await waitFor("the newer commit's diff", () =>
		app.staging.addedLines().includes("after"),
	);
	expect(app.diffPane.selectedPath()).toBe("one.txt");
});

it("counts the lines the commit added to a file and removed from it", async () => {
	const app = await setup({ repo: EDITED_TWICE });
	await app.repo.open();

	await app.repo.selectCommit("write middle");

	await expect(app.commitDetail.linesChanged("one.txt")).resolves.toBe("+1 −1");
});

it.each(["Shift+F10", "ContextMenu"] as const)(
	"opens the file's menu with %s",
	async (key) => {
		const app = await setup({ repo: EDITED_TWICE });
		await app.repo.open();
		await app.repo.selectCommit("write middle");
		await app.commitDetail.openFile("one.txt");

		await app.commitDetail.openFileMenuWithKey(key);
		app.contextMenu.choose("Copy Relative Path");

		expect(app.clipboard.text).toBe("one.txt");
	},
);

it("lists a file a commit turned into a link once, with both its contents", async () => {
	const app = await setup({ repo: EDITED_TWICE });
	const target = git(app.repo.path, ["hash-object", "-w", "--stdin"], {
		input: "elsewhere.txt",
	}).trim();
	git(app.repo.path, [
		"update-index",
		"--cacheinfo",
		`120000,${target},one.txt`,
	]);
	commit(app.repo.path, "point elsewhere");
	await app.repo.open();

	await app.repo.selectCommit("point elsewhere");
	await app.commitDetail.openFile("one.txt");

	await waitFor("the link's target", () =>
		app.staging.addedLines().includes("elsewhere.txt"),
	);
	expect(app.staging.removedLines()).toEqual(["after"]);
	expect(app.commitDetail.files()).toHaveLength(1);
});

it("opens a file whose name is not UTF-8, told apart from one spelled like it", async () => {
	const app = await setupLookalikes();
	await app.repo.selectCommit("both names");
	const lookalikes = app.commitDetail
		.files()
		.filter((row) => row.includes("f\\xff.md"));

	await app.repo.selectCommit("raw only");
	await app.commitDetail.openFile("f\\xff.md");

	await expect(
		waitFor("the edited line", () => app.staging.addedLines()[0]),
	).resolves.toBe("edited raw line");
	expect(app.diffPane.selectedPath()).toBe("f\\xff.md");
	expect(app.diffPane.disabledActionReasons()).toEqual(
		expect.arrayContaining([
			"Comments require a UTF-8 file path",
			"Markdown previews require a UTF-8 file path",
		]),
	);
	expect(lookalikes).toHaveLength(2);
	expect(lookalikes.filter((row) => row.includes("Byte escapes"))).toHaveLength(
		1,
	);
});

it("lists the history of a file whose name is not UTF-8 without its lookalike's", async () => {
	const app = await setupLookalikes();
	await app.repo.selectCommit("raw only");
	await app.commitDetail.openFileMenu("f\\xff.md");

	app.contextMenu.choose("Show File History");
	const listed = await app.fileHistory.changes();
	await app.fileHistory.choose("both names");

	expect(listed.map(({ summary }) => summary)).toEqual([
		"raw only",
		"both names",
	]);
	const version = await app.fileHistory.version();
	expect(version.lines).toEqual(["original raw line"]);
});

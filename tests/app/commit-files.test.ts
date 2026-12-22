import { execFileSync } from "node:child_process";
import { afterEach, expect, it } from "vitest";
import { withoutDevelopersGit } from "./harness/git-environment.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

afterEach(teardown);

/** One file changed twice after it was added. */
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
	await app.repo.openCommitFile("one.txt");
	await waitFor(
		"the middle commit's diff",
		() => app.staging.addedLines().includes("middle") || null,
	);

	await app.repo.stepToNewerCommit();

	await waitFor(
		"the newer commit's diff",
		() => app.staging.addedLines().includes("after") || null,
	);
	expect(app.diffPane.selectedPath()).toBe("one.txt");
});

it.each(["Shift+F10", "ContextMenu"] as const)(
	"opens the file's menu with %s",
	async (key) => {
		const app = await setup({ repo: EDITED_TWICE });
		await app.repo.open();
		await app.repo.selectCommit("write middle");
		await app.repo.openCommitFile("one.txt");

		await app.repo.openFileMenuWithKey(key);
		app.contextMenu.choose("Copy Relative Path");

		expect(app.clipboard.text).toBe("one.txt");
	},
);

const gitEnv = withoutDevelopersGit();

function commit(repo: string, subject: string) {
	execFileSync("git", ["commit", "-qm", subject], { cwd: repo, env: gitEnv });
}

/** Insert a path into Git directly because the checkout filesystem may reject its bytes. */
function stagePath(repo: string, name: Buffer, text: string) {
	const blob = execFileSync("git", ["hash-object", "-w", "--stdin"], {
		cwd: repo,
		env: gitEnv,
		input: text,
		encoding: "utf8",
	}).trim();
	execFileSync("git", ["update-index", "-z", "--index-info"], {
		cwd: repo,
		env: gitEnv,
		input: Buffer.concat([Buffer.from(`100644 ${blob}\t`), name, Buffer.of(0)]),
	});
}

/** Two names that read the same once decoded, one of them not UTF-8, both
 *  added in one commit and then edited in one each. */
async function setupLookalikes() {
	const app = await setup({ repo: { steps: [] } });
	const raw = Buffer.concat([Buffer.from([0x66, 0xff]), Buffer.from(".md")]);
	const sibling = Buffer.from("f�.md");
	stagePath(app.repo.path, raw, "original raw line\n");
	stagePath(app.repo.path, sibling, "sibling line\n");
	stagePath(app.repo.path, Buffer.from("f\\xff.md"), "literal byte escapes\n");
	commit(app.repo.path, "both names");
	stagePath(app.repo.path, sibling, "edited sibling\n");
	commit(app.repo.path, "sibling only");
	stagePath(app.repo.path, raw, "edited raw line\n");
	commit(app.repo.path, "raw only");

	await app.repo.open();
	return app;
}

it("opens a file whose name is not UTF-8, told apart from one spelled like it", async () => {
	const app = await setupLookalikes();
	await app.repo.selectCommit("both names");
	const lookalikes = app.repo
		.commitFiles()
		.filter((row) => row.includes("f\\xff.md"));

	await app.repo.selectCommit("raw only");
	await app.repo.openCommitFile("f\\xff.md");

	await expect(
		waitFor("the edited line", () => app.staging.addedLines()[0] ?? null),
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
	await app.repo.commitFileContextMenu("f\\xff.md");

	app.contextMenu.choose("Show file history");
	const listed = await app.fileHistory.changes();
	await app.fileHistory.choose("both names");

	expect(listed.map(({ summary }) => summary)).toEqual([
		"raw only",
		"both names",
	]);
	expect((await app.fileHistory.version()).lines).toEqual([
		"original raw line",
	]);
});

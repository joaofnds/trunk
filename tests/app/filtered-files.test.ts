import { afterEach, describe, expect, it } from "vitest";
import { git } from "./harness/git.js";
import { setup, teardown } from "./harness/index.js";

const FILE = "token.key";
const COMMITTED = "nothing yet\n";

describe("a file the repository's filter hides from git, as git-crypt does", () => {
	afterEach(teardown);

	it("is staged as the filter makes it", async () => {
		const app = await setup({
			repo: {
				steps: [
					{
						step: "file",
						path: ".gitattributes",
						content: "*.key filter=hide\n",
					},
					{ step: "file", path: FILE, content: COMMITTED },
					{ step: "commit", message: "Add a hidden file" },
					{ step: "file", path: FILE, content: "a secret\n" },
				],
			},
		});
		git(app.repo.path, ["config", "filter.hide.clean", "sed s/secret/hidden/"]);
		await app.repo.open();
		await app.staging.open();

		await app.staging.stageFile(FILE);
		await app.settled();

		expect(git(app.repo.path, ["show", `:${FILE}`])).toBe("a hidden\n");
		expect(app.repo.workingTreeFile(FILE)).toBe("a secret\n");
	});
});

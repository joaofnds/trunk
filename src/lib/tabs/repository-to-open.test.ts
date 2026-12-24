import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { repositoryToOpen } from "./repository-to-open.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe("repositoryToOpen", () => {
	it("opens a repository's root as chosen", async () => {
		host.seedResponse("enclosing_repository", null);

		expect(await repositoryToOpen("/code/trunk", () => true)).toBe(
			"/code/trunk",
		);
		expect(host.dialog.questions).toEqual([]);
	});

	it("opens the repository a chosen folder lies inside once the user agrees", async () => {
		host.seedResponse("enclosing_repository", "/code/trunk");
		host.dialog.confirms();

		const opened = await repositoryToOpen("/code/trunk/src", () => true);

		expect(opened).toBe("/code/trunk");
		expect(host.dialog.questions).toEqual([
			"/code/trunk/src is a folder inside the repository /code/trunk. Open that repository?",
		]);
		expect(host.dialog.confirmButtons).toEqual(["Open Repository"]);
	});

	it("shows a line break in the folder's path as a mark, so the path cannot add lines to the question", async () => {
		host.seedResponse("enclosing_repository", "/code/trunk");
		host.dialog.dismisses();

		await repositoryToOpen("/code/trunk/a\u2028b", () => true);

		expect(host.dialog.questions).toEqual([
			"/code/trunk/a\ufffdb is a folder inside the repository /code/trunk. Open that repository?",
		]);
	});

	it("opens nothing when the user declines the repository above the folder", async () => {
		host.seedResponse("enclosing_repository", "/code/trunk");
		host.dialog.dismisses();

		expect(await repositoryToOpen("/code/trunk/src", () => true)).toBeNull();
	});
});

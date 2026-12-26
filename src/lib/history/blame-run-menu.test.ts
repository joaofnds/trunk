import { beforeEach, describe, expect, it } from "vitest";
import { aLineAuthor } from "../../__tests__/helpers/fake-line-authors.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { pathKey } from "../files/file-status.js";
import { showBlameRunMenu } from "./blame-run-menu.js";
import type { LineAuthor } from "./line-author.js";

const CLICK = new MouseEvent("contextmenu");
const CHANGE = aLineAuthor("Ana Lima", {
	commit: "fade",
	path: pathKey("src/backoff.ts"),
});

describe("showBlameRunMenu", () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("offers the change and the file before it", async () => {
		await showBlameRunMenu({
			opener: CLICK,
			change: CHANGE,
			onopen: () => {},
			onbefore: () => {},
		});

		expect(host.contextMenu.groups()).toEqual([
			["Show This Change", "Show File Before This Change"],
		]);
	});

	it.each([
		["Show This Change", { opened: [CHANGE], before: [] }],
		["Show File Before This Change", { opened: [], before: [CHANGE] }],
	])("hands the change on at %s", async (label, asked) => {
		const opened: LineAuthor[] = [];
		const before: LineAuthor[] = [];
		await showBlameRunMenu({
			opener: CLICK,
			change: CHANGE,
			onopen: (author) => opened.push(author),
			onbefore: (author) => before.push(author),
		});

		host.contextMenu.choose(label);

		expect({ opened, before }).toEqual(asked);
	});

	it("offers no file before a change that had no parent", async () => {
		await showBlameRunMenu({
			opener: CLICK,
			change: aLineAuthor("Ana Lima", null),
			onopen: () => {},
			onbefore: () => {},
		});

		expect(host.contextMenu.groups()).toEqual([["Show This Change"]]);
	});
});

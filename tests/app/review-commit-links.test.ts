import { afterEach, describe, expect, it } from "vitest";
import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { reviewNaming } from "./histories/commit-named-in-review.js";

describe("a commit named in a review", () => {
	afterEach(teardown);

	it("is a link in a comment, where an unknown hash and a branch are none", async () => {
		const { app, shortHash } = await reviewNaming(
			(hash) =>
				`Compare with ${hash}, 0000000000000000000000000000000000000000, or decaffe. [${hash} docs](https://example.com)`,
		);

		await waitFor(
			"the links in the comment",
			() => app.threads.commentLinks().length === 2,
		);

		expect(app.threads.commentLinks()).toEqual([
			shortHash,
			`${shortHash} docs`,
		]);
	});

	it("gives its whole SHA from the link in a reply that writes it in capitals", async () => {
		const { app, shortHash, fullHash } = await reviewNaming(() => "Look.");
		const inCapitals = shortHash.toUpperCase();
		await app.threads.writeReply(`See \`${inCapitals}\`.`);
		await app.threads.submitReply();

		await app.threads.commitLinkMenu(inCapitals, app.contextMenu);
		app.contextMenu.choose("Copy SHA");

		const copied = await waitFor("the copied SHA", () => app.clipboard.text);
		expect(copied).toBe(fullHash);
	});

	it("is a link in the text and the code block of an edited comment", async () => {
		const { app, shortHash, fullHash } = await reviewNaming(() => "Look.");
		const shortestHash = shortHash.slice(0, 4);

		await app.threads.startRootEdit();
		await app.threads.writeRootEdit(
			`Compare with ${fullHash}.\n\n\`\`\`\ngit show ${shortestHash}\n\`\`\``,
		);
		await app.threads.saveRootEdit();
		await waitFor(
			"the links in the edited comment",
			() => app.threads.commentLinks().length === 2,
		);

		expect(app.threads.commentLinks()).toEqual([fullHash, shortestHash]);
	});

	it("opens from the comment", async () => {
		const { app, shortHash } = await reviewNaming((hash) => `See ${hash}.`);

		await app.threads.openCommitLink(shortHash);

		await waitFor(
			"the commit the comment names",
			() => app.commitDetail.summary() === "Original",
		);
	});

	it("opens from the line that says it addressed the thread", async () => {
		const { app, shortHash } = await reviewNaming(() => "Look.");
		await app.agent.address(app.threads.ids()[0], shortHash);
		await app.events.reviewStoreChanged();
		await app.elapseUntil(
			"the line on the commit that addressed the thread",
			() => app.threads.commentLinks().includes(shortHash),
		);

		await app.threads.openCommitLink(shortHash);

		await waitFor(
			"the commit that addressed the thread",
			() => app.commitDetail.summary() === "Original",
		);
	});
});

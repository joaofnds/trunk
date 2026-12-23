import { afterEach, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

afterEach(teardown);

it("copies a commit reference inside the review and follows it on click", async () => {
	const path = "main.txt";
	const app = await setup({
		repo: {
			steps: [
				{ step: "file", path, content: "before\n" },
				{ step: "commit", message: "Original" },
				{ step: "file", path, content: "after\n" },
				{ step: "commit", message: "Fix" },
				{ step: "branch", name: "decaffe" },
			],
		},
	});
	await app.repo.open();
	const hash = app.repo.shaOf("Original");
	const replyHash = hash.toUpperCase();
	await app.repo.contextMenu("Original");
	app.contextMenu.choose("Copy SHA");
	const fullHash = await waitFor(
		"the original commit's SHA from the graph",
		() => app.clipboard.text,
	);
	app.clipboard.reset();

	await app.repo.selectCommit("Fix");
	await app.repo.openCommitFile(path);
	await app.composer.commentOnHunk(0);
	await app.composer.write(
		`Compare with ${hash}, 0000000000000000000000000000000000000000, or decaffe. [${hash} docs](https://example.com)`,
	);
	await app.composer.submit();
	await app.review.openPanel();
	await app.threads.writeReply(`See \`${replyHash}\`.`);
	await app.threads.submitReply();

	await app.threads.commitLinkMenu(replyHash, app.contextMenu);
	app.contextMenu.choose("Copy SHA");
	const copied = await waitFor(
		"the copied commit hash",
		() => app.clipboard.text,
	);
	expect(copied).toBe(fullHash);
	expect(app.threads.commentLinks()).toEqual([hash, `${hash} docs`, replyHash]);

	const shortestHash = hash.slice(0, 4);
	await app.threads.startRootEdit();
	await app.threads.writeRootEdit(
		`Compare with ${fullHash}.\n\n\`\`\`\ngit show ${shortestHash}\n\`\`\``,
	);
	await app.threads.saveRootEdit();
	await app.agent.address(app.threads.ids()[0], hash);
	await app.events.reviewStoreChanged();
	await app.elapseUntil("the linked addressed event and edited comment", () =>
		app.threads.commentLinks().join(" ") ===
		[fullHash, shortestHash, replyHash, hash].join(" ")
			? true
			: null,
	);

	await app.threads.openCommitLink(fullHash);
	await waitFor("the commit opened from the comment", () =>
		app.repo.selectedCommitSummary() === "Original" ? true : null,
	);

	await app.repo.selectCommit("Fix");
	await app.review.openPanel();
	await app.threads.openCommitLink(hash);
	await waitFor("the commit opened from the addressed event", () =>
		app.repo.selectedCommitSummary() === "Original" ? true : null,
	);
});

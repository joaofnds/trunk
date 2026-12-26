import { afterEach, describe, expect, it } from "vitest";
import { BODY_CLAMP_LINES } from "../../src/lib/commit/commit-body-clamp.js";
import {
	scrollsVertically,
	verticalScrollersAround,
} from "./drivers/vertical-scrollers.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const LONG_BODY = Array.from(
	{ length: BODY_CLAMP_LINES + 12 },
	(_, i) => `body line ${i}`,
).join("\n");

const LONG_MESSAGE: RepoSpec = {
	steps: [
		{ step: "file", path: "first.txt", content: "one\n" },
		{ step: "commit", message: "short subject" },
		{ step: "file", path: "second.txt", content: "two\n" },
		{ step: "commit", message: `long subject\n\n${LONG_BODY}` },
	],
};

const BODY = '[data-testid="commit-body"]';

function body(): HTMLElement | null {
	return document.querySelector<HTMLElement>(BODY);
}

function toggle(): HTMLButtonElement | null {
	const buttons = Array.from(
		document.querySelectorAll<HTMLButtonElement>("button"),
	);
	return (
		buttons.find((b) =>
			/^Show (more|less)$/.test(b.textContent?.trim() ?? ""),
		) ?? null
	);
}

async function openLongCommit() {
	const app = await setup({ repo: LONG_MESSAGE });
	await app.repo.open();
	await app.repo.selectCommit("long subject");
	await waitFor("the commit body", () => body());
	await app.settled();
	return app;
}

describe("a commit body longer than the panel shows", () => {
	afterEach(teardown);

	it("clamps, and the reader can open it and close it again", async () => {
		const app = await openLongCommit();

		expect(body()?.dataset.clamped).toBe("true");
		expect(toggle()?.textContent?.trim()).toBe("Show more");

		toggle()?.click();
		await app.settled();
		expect(body()?.dataset.clamped).toBe("false");
		expect(toggle()?.textContent?.trim()).toBe("Show less");

		toggle()?.click();
		await app.settled();
		expect(body()?.dataset.clamped).toBe("true");
	});

	it("does not add a second vertical scroller in the detail panel", async () => {
		await openLongCommit();

		const shown = await waitFor("the commit body", body);
		expect(verticalScrollersAround(shown)).toHaveLength(1);
		expect(scrollsVertically(shown)).toBe(false);
	});

	it("leaves the file list rendered while the body is clamped", async () => {
		const app = await openLongCommit();

		expect(body()?.dataset.clamped).toBe("true");
		expect(app.commitDetail.files().join(" ")).toContain("second.txt");
	});

	it("offers no control on a commit whose message is only a subject", async () => {
		const app = await setup({ repo: LONG_MESSAGE });
		await app.repo.open();
		await app.repo.selectCommit("short subject");
		await app.settled();

		expect(body()).toBeNull();
		expect(toggle()).toBeNull();
	});

	it("clamps again when the reader moves to another commit", async () => {
		const app = await openLongCommit();

		toggle()?.click();
		await app.settled();
		expect(body()?.dataset.clamped).toBe("false");

		await app.repo.selectCommit("short subject");
		await app.settled();
		await app.repo.selectCommit("long subject");
		await waitFor("the commit body", () => body());
		await app.settled();

		expect(body()?.dataset.clamped).toBe("true");
	});
});

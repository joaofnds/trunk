import { afterEach, describe, expect, it } from "vitest";
import type { RepositoryReviews } from "../../src/lib/command-replies.js";
import { dayIn } from "./harness/day-in.js";
import { HostClient, type RepoSpec } from "./harness/host-client.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "notes.txt", content: "one\n" },
		{ step: "commit", message: "Add notes" },
	],
};

/** Their clocks are 26 hours apart, so at any moment one of them shows another
 *  day than UTC. */
const ZONES = ["Etc/GMT+12", "Etc/GMT-14"];

describe("a new review's title", () => {
	let host: HostClient | undefined;

	afterEach(async () => {
		await host?.shutdown();
		host = undefined;
	});

	it.each(ZONES)("carries the day it is in %s", async (timeZone) => {
		host = await HostClient.spawn({ timeZone });
		const path = await host.seedRepo(ONE_COMMIT);
		await host.invoke("open_repo", { path });

		await host.invoke("create_review", { path });

		const listed = await host.invoke<RepositoryReviews>("read_reviews", {
			path,
		});
		const today = dayIn(timeZone, listed.reviews[0]?.created_at ?? 0);
		expect(listed.reviews.map((review) => review.title)).toEqual([
			`Review ${today}`,
		]);
	});
});

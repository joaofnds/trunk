import { afterEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "./fakes/scheduler.js";
import { HostClient } from "./harness/host-client.js";
import {
	abandonWaits,
	describeTimeout,
	driveWaitsWith,
	waitFor,
} from "./harness/wait.js";
import { describeWindow } from "./harness/window-text.js";

const NEVER = () => null;

describe("a wait that times out", () => {
	afterEach(() => {
		describeTimeout(null);
		driveWaitsWith(null);
	});

	it("drives registered application work between polls", async () => {
		let ready = false;
		let drives = 0;
		driveWaitsWith((elapsedMs) => {
			drives += 1;
			expect(elapsedMs).toBe(5);
			ready = true;
		});

		await expect(
			waitFor("virtual work", () => (ready ? true : null)),
		).resolves.toBe(true);
		expect(drives).toBe(1);
	});

	it("names what it was waiting for", async () => {
		const expired = waitFor("the stash in the graph", NEVER, 0);

		await expect(expired).rejects.toThrow("the stash in the graph");
	});

	it("reports the outstanding host commands when a source is registered", async () => {
		describeTimeout(() => "invoke #7 list_commits, outstanding 4200ms");

		const expired = waitFor("the graph", NEVER, 0);

		await expect(expired).rejects.toThrow(
			"invoke #7 list_commits, outstanding 4200ms",
		);
	});

	it("still fails cleanly when the source itself throws", async () => {
		describeTimeout(() => {
			throw new Error("diagnostics blew up");
		});

		const expired = waitFor("the graph", NEVER, 0);

		await expect(expired).rejects.toThrow("the graph");
	});
});

describe("a wait still going when its test ends", () => {
	it("gives up without looking again", async () => {
		let looks = 0;
		const left = waitFor("a window that is gone", () => {
			looks += 1;
			return null;
		});

		abandonWaits();

		await expect(left).rejects.toThrow("a window that is gone");
		expect(looks).toBe(1);
	});

	it("is named, so a timed-out test says where it stood", async () => {
		const left = waitFor("the review panel", NEVER);

		const named = abandonWaits();

		expect(named).toEqual(["the review panel"]);
		await expect(left).rejects.toThrow();
	});

	it("leaves the next test's waits alone", async () => {
		abandonWaits();

		await expect(waitFor("the next window", () => true)).resolves.toBe(true);
	});

	it("is not named once it has ended", async () => {
		await waitFor("the graph", () => true);

		expect(abandonWaits()).toEqual([]);
	});
});

describe("what a wait that times out says of the window", () => {
	afterEach(() => {
		document.body.replaceChildren();
	});

	it("quotes each notice on show", () => {
		document.body.innerHTML =
			'<div role="status">Not connected to delta.</div><p role="alert">Could not load\n  commit details</p>';

		expect(describeWindow()).toBe(
			"the window says:\n  Not connected to delta.\n  Could not load commit details",
		);
	});

	it("quotes each option an open dialog lists", () => {
		document.body.innerHTML =
			'<dialog open><button role="option">delta Sharing is broken</button></dialog>';

		expect(describeWindow()).toBe(
			"the window says:\n  delta Sharing is broken",
		);
	});

	it("says so when no notice is on show", () => {
		document.body.innerHTML = '<div role="status"></div>';

		expect(describeWindow()).toBe("the window says nothing of a failure");
	});
});

describe("the application scheduler", () => {
	it("fires every timer inside an interval in deadline order", () => {
		const scheduler = new FakeScheduler();
		const fired: string[] = [];
		scheduler.setTimeout(() => fired.push("later"), 200);
		scheduler.setTimeout(() => fired.push("earlier"), 100);

		scheduler.advanceBy(200);

		expect(fired).toEqual(["earlier", "later"]);
	});
});

describe("a host client's outstanding commands", () => {
	let host: HostClient | undefined;

	afterEach(async () => {
		await host?.shutdown();
		host = undefined;
	});

	it("reads as none while nothing is in flight", async () => {
		host = await HostClient.spawn();

		expect(host.describeOutstanding()).toContain("no host command outstanding");
	});

	it("names the command still waiting on the host", async () => {
		host = await HostClient.spawn();
		const path = await host.seedRepo({
			steps: [
				{ step: "file", path: "README.md", content: "hello" },
				{ step: "commit", message: "Initial commit" },
			],
		});
		await host.invoke("open_repo", { path });

		const inFlight = host.invoke("list_refs", { path });
		const described = host.describeOutstanding();
		await inFlight;

		expect(described).toContain("list_refs");
	});

	it("includes the host's stderr so a crash is visible", async () => {
		host = await HostClient.spawn();

		expect(host.describeOutstanding()).toContain("host stderr");
	});
});

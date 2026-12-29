import { afterEach, describe, expect, it } from "vitest";
import { HostClient } from "./harness/host-client.js";
import { never } from "./harness/never.js";
import {
	abandonWaits,
	describeTimeout,
	driveWaitsWith,
	waitFor,
	waitForSome,
	waitPastDeadline,
} from "./harness/wait.js";
import { describeWindow } from "./harness/window-text.js";

describe(waitFor, () => {
	it.each([null, undefined, false])(
		"looks again after reading %s",
		async (notYet) => {
			const readings = [notYet, "shown"];

			const read = await waitFor("the graph", () => readings.shift());

			expect(read).toBe("shown");
		},
	);

	it.each(["", 0])("gives back a reading of %j", async (reading) => {
		const read = await waitFor("the subject", () => reading);

		expect(read).toBe(reading);
	});
});

describe(waitForSome, () => {
	it("looks again while the list is empty", async () => {
		const readings = [[], ["First"]];

		const rows = await waitForSome("the commits", () => readings.shift() ?? []);

		expect(rows).toEqual(["First"]);
	});
});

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

		await waitFor("virtual work", () => ready);

		expect(drives).toBe(1);
	});

	it("names what it was waiting for", async () => {
		const expired = waitPastDeadline("the stash in the graph");

		await expect(expired).rejects.toThrow("the stash in the graph");
	});

	it("reports the outstanding host commands when a source is registered", async () => {
		describeTimeout(() => "invoke #7 list_commits, outstanding 4200ms");

		const expired = waitPastDeadline("the graph");

		await expect(expired).rejects.toThrow(
			"invoke #7 list_commits, outstanding 4200ms",
		);
	});

	it("still fails cleanly when the source itself throws", async () => {
		describeTimeout(() => {
			throw new Error("diagnostics blew up");
		});

		const expired = waitPastDeadline("the graph");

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
		const left = waitFor("the review panel", never);

		const named = abandonWaits();

		expect(named).toEqual(["the review panel"]);
		await expect(left).rejects.toThrow();
	});

	it("leaves the next test's waits alone", async () => {
		abandonWaits();

		await expect(waitFor("the next window", () => "open")).resolves.toBe(
			"open",
		);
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

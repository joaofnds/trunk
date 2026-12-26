import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { sharingAs } from "../../__tests__/helpers/shown-settings.js";
import { SharingSteps } from "./sharing-steps.svelte.js";

describe(SharingSteps, () => {
	let host: RepositoryReadHost;
	let steps: SharingSteps;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		steps = new SharingSteps();
	});

	it("keeps a step's answer when a read begun before it answers later", async () => {
		const read = host.holdNextReply("sharing_state");
		host.seedResponse("sharing_turn_on", sharingAs("on"));
		const reread = steps.reread();
		await steps.take("turn-on");

		read.release(sharingAs("off"));
		await reread;

		expect(steps.current?.sharing.kind).toBe("on");
	});

	it("says nothing of a read that fails once a step began after it", async () => {
		const read = host.holdNextReply("sharing_state");
		host.seedResponse("sharing_turn_on", sharingAs("on"));
		const reread = steps.reread();
		await steps.take("turn-on");

		read.reject("Tailscale did not answer in time");
		await reread;

		expect(steps.trouble).toBeNull();
	});

	it("does not read again while a step is under way", async () => {
		const turningOff = host.holdNextReply("sharing_turn_off");
		const step = steps.take("turn-off");

		await steps.reread();
		turningOff.release({ state: sharingAs("off"), left: [] });
		await step;

		expect(host.count("sharing_state")).toBe(0);
	});
});

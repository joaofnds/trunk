import { afterEach, describe, expect, it } from "vitest";
import { HostClient } from "./harness/host-client.js";
import { waitFor } from "./harness/wait.js";

describe("a host ended by a signal during a try at a machine that never connects", () => {
	let host: HostClient | undefined;

	afterEach(async () => {
		await host?.shutdown();
		host = undefined;
	});

	it.each(["SIGINT", "SIGTERM", "SIGHUP"] as const)(
		"leaves no connection of its own waiting when ended by %s",
		async (signal) => {
			host = await HostClient.spawn({ otherMachines: true });
			await host.otherMachines.neverConnect("delta");
			const opening = host.invoke("open_repo", {
				path: "tailnet://delta/repository",
			});
			const ended = expect(opening).rejects.toThrow(`signal ${signal}`);
			await waitFor("a connection that waits to be made", () =>
				host?.otherMachines.stillWaiting().length ? true : null,
			);

			await host.endedBy(signal);

			await ended;
			expect(await host.otherMachines.leftRunning()).toEqual([]);
		},
	);
});

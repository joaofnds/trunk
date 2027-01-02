import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { RefsResponse } from "../../src/lib/command-replies.js";
import { filesUnder } from "./harness/files-under.js";
import { HeardOutput } from "./harness/heard-output.js";
import { HeldTailscale } from "./harness/held-tailscale.js";
import {
	HostClient,
	type RepoSpec,
	type SpecStep,
} from "./harness/host-client.js";
import { isRunning } from "./harness/processes.js";
import { settles, turnOfTheEventLoop } from "./harness/settling.js";
import { waitFor } from "./harness/wait.js";

const LONGER_THAN_ONE_READ = 200_000;

describe("host client", () => {
	const oneCommit: RepoSpec = {
		steps: [
			{ step: "file", path: "README.md", content: "hello" },
			{ step: "commit", message: "Initial commit" },
		],
	};
	let host: HostClient | undefined;

	afterEach(async () => {
		await host?.shutdown();
		host = undefined;
	});

	it("answers list_refs for a seeded repository", async () => {
		host = await HostClient.spawn();
		const path = await host.seedRepo(oneCommit);
		await host.invoke("open_repo", { path });

		const refs = await host.invoke<RefsResponse>("list_refs", { path });

		expect(refs.local.map((branch) => branch.name)).toEqual(["main"]);
	});

	it("seeds a repository as one pack and no loose object", async () => {
		host = await HostClient.spawn();

		const path = await host.seedRepo(oneCommit);

		const objects = join(path, ".git", "objects");
		const looseDirs = readdirSync(objects).filter((name) =>
			/^[0-9a-f]{2}$/.test(name),
		);
		const packs = readdirSync(join(objects, "pack")).filter((name) =>
			name.endsWith(".pack"),
		);
		expect(looseDirs).toEqual([]);
		expect(packs).toHaveLength(1);
	});

	it("writes preferences under its temporary home", async () => {
		host = await HostClient.spawn();

		await host.invoke("prefs_set", { key: "zoom_level", value: 1.25 });

		expect(filesUnder(host.home)).toContain("trunk-prefs.json");
	});

	it("runs the reply hook before the reply's promise settles", async () => {
		host = await HostClient.spawn();
		const order: string[] = [];

		const answered = host.invoke("prefs_get", { key: "zoom_level" }, () =>
			order.push("hook"),
		);
		await answered.then(() => order.push("promise"));

		expect(order).toEqual(["hook", "promise"]);
	});

	it.each([
		["line", "\u2028"],
		["paragraph", "\u2029"],
	])(
		"answers with text that holds a Unicode %s separator",
		async (_, separator) => {
			host = await HostClient.spawn();
			const text = `before${separator}after`;
			await host.invoke("prefs_set", { key: "note", value: text });

			const answered = await host.invoke("prefs_get", { key: "note" });

			expect(answered).toBe(text);
		},
	);

	it("answers with text that takes more than one read of the pipe", async () => {
		host = await HostClient.spawn();
		const text = "a".repeat(LONGER_THAN_ONE_READ);
		await host.invoke("prefs_set", { key: "note", value: text });

		const answered = await host.invoke("prefs_get", { key: "note" });

		expect(answered).toBe(text);
	});

	it("answers a command while one sent before it waits for a machine", async () => {
		host = await HostClient.spawn({ otherMachines: true });
		await host.otherMachines.hang("delta");
		const opening = settles(
			host.invoke("open_repo", { path: "tailnet://delta/repository" }),
		);
		await waitFor(
			"a connection that never answers",
			() => host?.otherMachines.stillWaiting().length === 1,
		);

		await host.invoke("prefs_get", { key: "zoom_level" });

		expect(opening()).toBe(false);
	});

	it("rejects a seed step it cannot parse", async () => {
		host = await HostClient.spawn();
		const unknown = { step: "teleport" } as unknown as SpecStep;

		const seeded = host.seedRepo({ steps: [unknown] });

		await expect(seeded).rejects.toThrow("unreadable request");
	});

	it("removes the temporary home on shutdown", async () => {
		const spawned = await HostClient.spawn();

		await spawned.shutdown();

		expect(existsSync(spawned.home)).toBe(false);
	});

	it("removes a repository it seeded on shutdown", async () => {
		const spawned = await HostClient.spawn();
		const repository = await spawned.seedRepo(oneCommit);

		await spawned.shutdown();

		expect(existsSync(repository)).toBe(false);
	});

	it("removes a repository seeded by a host that ended by itself", async () => {
		const spawned = await HostClient.spawn();
		const repository = await spawned.seedRepo(oneCommit);
		await spawned.inputEnds();

		await spawned.shutdown();

		expect(existsSync(repository)).toBe(false);
	});

	it("ends a host that has stopped answering on shutdown", async () => {
		const stopped = await HostClient.spawn();
		process.kill(stopped.pid, "SIGSTOP");

		await stopped.shutdown({ graceMs: 0 });

		expect(isRunning(stopped.pid)).toBe(false);
	});

	it("lets a program the host left running finish on shutdown", async () => {
		const spawned = await HostClient.spawn();
		const tailscale = new HeldTailscale(spawned.home);
		void spawned.invoke("open_repo", { path: "tailnet://delta/repository" });
		await waitFor("Tailscale to be asked", () => tailscale.pid());

		const shutdown = spawned.shutdown();
		await waitFor("the host to end", () => !isRunning(spawned.pid));
		tailscale.release();
		await shutdown;

		expect(tailscale.finished()).toBe(true);
	});

	it("kills a program still running once the grace is over", async () => {
		const spawned = await HostClient.spawn();
		const tailscale = new HeldTailscale(spawned.home);
		void spawned.invoke("open_repo", { path: "tailnet://delta/repository" });
		const pid = await waitFor("Tailscale to be asked", () => tailscale.pid());

		await spawned.shutdown({ graceMs: 0 });

		await waitFor("Tailscale to end", () => !isRunning(pid));
		expect(tailscale.finished()).toBe(false);
	});

	it("ends by itself when its input ends while a command waits for a machine", async () => {
		host = await HostClient.spawn({ otherMachines: true });
		await host.otherMachines.hang("delta");
		const opening = host.invoke("open_repo", {
			path: "tailnet://delta/repository",
		});
		const ended = expect(opening).rejects.toThrow("exited with code 1");
		await waitFor(
			"a connection that never answers",
			() => host?.otherMachines.stillWaiting().length === 1,
		);

		await host.inputEnds();

		await ended;
		expect(isRunning(host.pid)).toBe(false);
	});

	it("never reaches this machine's own Tailscale", async () => {
		host = await HostClient.spawn();

		const opening = host.invoke("open_repo", {
			path: "tailnet://delta/repository",
		});

		await expect(opening).rejects.toThrow(
			"Tailscale could not be run on this machine",
		);
	});

	it("leaves a command still waiting when the application quits unanswered, as a closed window leaves it", async () => {
		host = await HostClient.spawn({ otherMachines: true });
		await host.otherMachines.hang("delta");
		const opening = host.invoke("open_repo", {
			path: "tailnet://delta/repository",
		});
		const settled = settles(opening);
		await waitFor(
			"a connection that never answers",
			() => host?.otherMachines.stillWaiting().length === 1,
		);

		await host.quit();
		await turnOfTheEventLoop();

		expect(settled()).toBe(false);
	});

	it("leaves a command sent after the application quit unanswered", async () => {
		host = await HostClient.spawn();
		await host.quit();

		const settled = settles(host.invoke("list_refs", { path: "/nowhere" }));
		await turnOfTheEventLoop();

		expect(settled()).toBe(false);
	});

	it("refuses a command sent after the application ended by itself, saying how it ended", async () => {
		host = await HostClient.spawn();
		await host.inputEnds();

		const sent = host.invoke("list_refs", { path: "/nowhere" });

		await expect(sent).rejects.toThrow("the host exited with code");
	});

	it("shuts down in order when asked to while a command waits for a machine", async () => {
		host = await HostClient.spawn({ otherMachines: true });
		await host.otherMachines.hang("delta");
		const opening = host.invoke("open_repo", {
			path: "tailnet://delta/repository",
		});
		const ended = expect(opening).rejects.toThrow("exited with code 0");
		await waitFor(
			"a connection that never answers",
			() => host?.otherMachines.stillWaiting().length === 1,
		);

		await host.inputEndsBehindARequestToShutDown();

		await ended;
	});

	it("shuts down in order when its input ends right behind the request to", async () => {
		host = await HostClient.spawn();
		await host.inputEndsBehindARequestToShutDown();

		const sent = host.invoke("list_refs", { path: "/nowhere" });

		await expect(sent).rejects.toThrow("exited with code 0");
	});

	it("leaves a repository in place as it ends, since a command it started may still be reading it", async () => {
		host = await HostClient.spawn();
		const repository = await host.seedRepo(oneCommit);

		await host.inputEndsBehindARequestToShutDown();

		expect(existsSync(repository)).toBe(true);
	});

	it("ends a CLI run that has not exited on shutdown", async () => {
		host = await HostClient.spawn();
		const repo = await host.seedRepo(oneCommit);
		const output = new HeardOutput();
		const ended = expect(
			host.cli(["review", "watch", "--repo", repo], output.hear),
		).rejects.toMatchObject({ cause: { name: "AbortError" } });
		await waitFor("the watch to begin", () =>
			output.text.startsWith("# watching"),
		);

		await host.shutdown();

		await ended;
	});

	it("refuses a CLI run once shut down", async () => {
		host = await HostClient.spawn();
		await host.shutdown();

		const run = host.cli(["--version"]);

		await expect(run).rejects.toThrow("host shut down");
	});
});

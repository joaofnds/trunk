import { listen } from "@tauri-apps/api/event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { sendCommand } from "./drivers/send-command.js";
import { FakeHostChannel } from "./fakes/host-channel.js";
import { TauriInternals } from "./harness/internals.js";
import { waitFor } from "./harness/wait.js";

describe(TauriInternals, () => {
	let host: FakeHostChannel;
	let internals: TauriInternals;

	beforeEach(() => {
		host = new FakeHostChannel();
		internals = new TauriInternals(host);
		internals.install();
	});

	afterEach(() => internals.uninstall());

	it("delivers an event read in the same turn as its listener's registration reply", () => {
		const received: unknown[] = [];
		void listen<string>("repo-changed", (event) =>
			received.push(event.payload),
		);

		host.reply(1);
		host.push("repo-changed", "/repo");

		expect(received).toEqual(["/repo"]);
	});

	it("withholds an event pushed before the registration reply", () => {
		const received: unknown[] = [];
		void listen<string>("repo-changed", (event) =>
			received.push(event.payload),
		);

		host.push("repo-changed", "/repo");
		host.reply(1);

		expect(received).toEqual([]);
	});

	it("describes the commands it sent, their answers and the events it read, in order", async () => {
		const graph = sendCommand("get_graph_prefix", { path: "/repo", loaded: 1 });
		host.push("repo-changed", { repo: "/repo", change: { kind: "unscoped" } });
		host.reply({ commits: [] });
		await graph;

		expect(internals.describeTrail()).toBe(
			[
				'sent get_graph_prefix {"loaded":1}',
				'read event repo-changed {"repo":"/repo","change":{"kind":"unscoped"}}, heard by 0 listeners',
				"answered get_graph_prefix",
			].join("\n"),
		);
	});

	it("describes a command the host refused with the reason it gave", async () => {
		const discard = sendCommand("discard_all", { path: "/repo" });

		host.fail({ code: "io_error", message: "Close the file." });
		await Promise.allSettled([discard]);

		expect(internals.describeTrail()).toBe(
			[
				"sent discard_all",
				'refused discard_all {"code":"io_error","message":"Close the file."}',
			].join("\n"),
		);
	});

	it("counts a command as pending in the turn its answer is read", async () => {
		const status = sendCommand("get_status", {
			path: "/repo",
			ignoreWhitespace: false,
		});

		host.reply(null);
		await status;

		expect(internals.pendingInvokes).toBe(1);
	});

	it("counts no command as pending once the turn its answer was read in has ended", async () => {
		const status = sendCommand("get_status", {
			path: "/repo",
			ignoreWhitespace: false,
		});

		host.reply(null);
		await status;

		await expect(
			waitFor("the count to fall", () => internals.pendingInvokes === 0),
		).resolves.toBe(true);
	});

	it("does not count a command the test holds back as running", () => {
		internals.held.every("get_status");

		void sendCommand("get_status", { path: "/repo", ignoreWhitespace: false });

		expect(internals.runningInvokes).toBe(0);
	});

	it("counts a held command as running from the moment it is released", () => {
		const release = internals.held.every("get_status");
		void sendCommand("get_status", { path: "/repo", ignoreWhitespace: false });

		release();

		expect(internals.runningInvokes).toBe(1);
	});

	it("counts a command as running in the turn its answer is read", async () => {
		const status = sendCommand("get_status", {
			path: "/repo",
			ignoreWhitespace: false,
		});

		host.reply(null);
		await status;

		expect(internals.runningInvokes).toBe(1);
	});

	it("keeps only the latest hundred entries of its trail", () => {
		for (let n = 0; n < 101; n++) host.push(`event-${n}`, null);

		const trail = internals.describeTrail().split("\n");
		expect(trail).toHaveLength(100);
		expect(trail[0]).toBe("read event event-1 null, heard by 0 listeners");
	});
});

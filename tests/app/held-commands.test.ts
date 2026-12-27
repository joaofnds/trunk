import { setImmediate } from "node:timers/promises";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { sendCommand } from "./drivers/send-command.js";
import { FakeHostChannel } from "./fakes/host-channel.js";
import { HeldCommands } from "./harness/held-commands.js";
import { TauriInternals } from "./harness/internals.js";

describe(HeldCommands, () => {
	let host: FakeHostChannel;
	let internals: TauriInternals;

	beforeEach(() => {
		host = new FakeHostChannel();
		internals = new TauriInternals(host);
		internals.install();
	});

	afterEach(() => internals.uninstall());

	describe("every", () => {
		it("keeps each call from the host", () => {
			internals.held.every("get_status");

			void sendCommand("get_status", { path: "/one", ignoreWhitespace: false });
			void sendCommand("get_status", { path: "/two", ignoreWhitespace: false });

			expect(internals.held.keptFromHost).toBe(2);
		});

		it("lets later calls through once released", () => {
			const release = internals.held.every("get_status");

			release();
			void sendCommand("get_status", {
				path: "/repo",
				ignoreWhitespace: false,
			});

			expect(internals.held.keptFromHost).toBe(0);
		});
	});

	describe("next", () => {
		it("lets the call after it through", () => {
			internals.held.next("get_status");

			void sendCommand("get_status", { path: "/one", ignoreWhitespace: false });
			void sendCommand("get_status", { path: "/two", ignoreWhitespace: false });

			expect(internals.held.keptFromHost).toBe(1);
		});

		it("lets a call with other arguments through", () => {
			internals.held.next("prefs_get", { key: "open_tabs" });

			void sendCommand("prefs_get", { key: "recent_repos" });

			expect(internals.held.keptFromHost).toBe(0);
		});

		it("says that the call has arrived", () => {
			const held = internals.held.next("get_status");

			void sendCommand("get_status", {
				path: "/repo",
				ignoreWhitespace: false,
			});

			expect(held.arrived).toBe(true);
		});
	});

	describe("nextReply", () => {
		it("gives the application the host's answer once released", async () => {
			const held = internals.held.nextReply("get_status");
			const status = sendCommand("get_status", {
				path: "/repo",
				ignoreWhitespace: false,
			});
			host.reply("clean");
			await setImmediate();

			held.release();

			await expect(status).resolves.toBe("clean");
		});
	});
});

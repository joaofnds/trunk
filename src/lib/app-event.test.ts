import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { subscribeToAppEvent } from "./app-event.js";

let host: RepositoryReadHost;
beforeEach(() => {
	host = new RepositoryReadHost();
	host.install();
});
afterEach(() => {
	host.dispose();
	vi.restoreAllMocks();
});

describe(subscribeToAppEvent, () => {
	it("hands each payload to the handler", async () => {
		const heard: Array<string | null> = [];
		const subscription = subscribeToAppEvent("reviews-changed", (it) =>
			heard.push(it),
		);

		await host.emit("reviews-changed", "/repo");

		expect(heard).toEqual(["/repo"]);
		subscription.stop();
	});

	it("hears nothing once stopped", async () => {
		const heard: Array<string | null> = [];
		const subscription = subscribeToAppEvent("reviews-changed", (it) =>
			heard.push(it),
		);
		await subscription.registered;

		subscription.stop();
		await host.emit("reviews-changed", "/repo");

		expect(heard).toEqual([]);
	});

	it("removes a listener that registers after the stop", async () => {
		const registration = host.holdNextReply("plugin:event|listen");
		const heard: Array<string | null> = [];
		const subscription = subscribeToAppEvent("reviews-changed", (it) =>
			heard.push(it),
		);
		await registration.entered;

		subscription.stop();
		registration.release(7);
		await subscription.registered;

		expect(host.count("plugin:event|unlisten")).toBe(1);
	});

	it("rejects when the listener cannot register", async () => {
		const registration = host.holdNextReply("plugin:event|listen");
		const subscription = subscribeToAppEvent("reviews-changed", () => {});
		await registration.entered;

		registration.reject({ code: "unknown_error", message: "listener denied" });

		await expect(subscription.registered).rejects.toMatchObject({
			message: "listener denied",
		});
	});
});
